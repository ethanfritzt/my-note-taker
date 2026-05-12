mod models;
mod schema;

use chrono::Utc;
use rusqlite::{params, Connection};
use uuid::Uuid;

pub use models::{AppState, MeetingDetail, MeetingStatus, MeetingSummary, TranscriptSegmentDetail};
pub use schema::initialize;

use models::row_status;

pub fn list_meetings(connection: &Connection) -> Result<Vec<MeetingSummary>, String> {
    let mut statement = connection
        .prepare(
            "SELECT id, title, created_at, status, duration_seconds
             FROM meetings
             ORDER BY created_at DESC",
        )
        .map_err(|error| format!("Could not load meetings: {error}"))?;

    let rows = statement
        .query_map([], |row| {
            Ok(MeetingSummary {
                id: row.get(0)?,
                title: row.get(1)?,
                created_at: row.get(2)?,
                status: row_status(row, 3)?,
                duration_seconds: row.get(4)?,
            })
        })
        .map_err(|error| format!("Could not read meetings: {error}"))?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("Could not parse meetings: {error}"))
}

pub fn create_meeting(connection: &Connection, title: &str) -> Result<MeetingDetail, String> {
    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();

    connection
        .execute(
            "INSERT INTO meetings (id, title, created_at, status)
             VALUES (?1, ?2, ?3, 'draft')",
            params![id, title, now],
        )
        .map_err(|error| format!("Could not create meeting: {error}"))?;

    get_meeting(connection, &id)
}

pub fn get_meeting(connection: &Connection, meeting_id: &str) -> Result<MeetingDetail, String> {
    let mut meeting = connection
        .query_row(
            "SELECT
                m.id,
                m.title,
                m.created_at,
                m.started_at,
                m.ended_at,
                m.status,
                m.audio_path,
                m.duration_seconds,
                t.text,
                n.content
             FROM meetings m
             LEFT JOIN transcripts t ON t.meeting_id = m.id
             LEFT JOIN notes n ON n.meeting_id = m.id
             WHERE m.id = ?1",
            params![meeting_id],
            |row| {
                Ok(MeetingDetail {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    created_at: row.get(2)?,
                    started_at: row.get(3)?,
                    ended_at: row.get(4)?,
                    status: row_status(row, 5)?,
                    audio_path: row.get(6)?,
                    duration_seconds: row.get(7)?,
                    transcript: row.get(8)?,
                    transcript_segments: Vec::new(),
                    notes: row.get(9)?,
                })
            },
        )
        .map_err(|error| format!("Could not load meeting: {error}"))?;

    meeting.transcript_segments = list_transcript_segments(connection, meeting_id)?;

    Ok(meeting)
}

pub fn delete_meeting(connection: &Connection, meeting_id: &str) -> Result<(), String> {
    let transaction = connection
        .unchecked_transaction()
        .map_err(|error| format!("Could not start delete transaction: {error}"))?;

    transaction
        .execute(
            "DELETE FROM transcript_words WHERE meeting_id = ?1",
            params![meeting_id],
        )
        .map_err(|error| format!("Could not delete meeting transcript words: {error}"))?;

    transaction
        .execute(
            "DELETE FROM transcript_segments WHERE meeting_id = ?1",
            params![meeting_id],
        )
        .map_err(|error| format!("Could not delete meeting transcript segments: {error}"))?;

    transaction
        .execute(
            "DELETE FROM transcripts WHERE meeting_id = ?1",
            params![meeting_id],
        )
        .map_err(|error| format!("Could not delete meeting transcript: {error}"))?;

    transaction
        .execute(
            "DELETE FROM notes WHERE meeting_id = ?1",
            params![meeting_id],
        )
        .map_err(|error| format!("Could not delete meeting notes: {error}"))?;

    let deleted_count = transaction
        .execute("DELETE FROM meetings WHERE id = ?1", params![meeting_id])
        .map_err(|error| format!("Could not delete meeting: {error}"))?;

    if deleted_count == 0 {
        return Err("Meeting was not found".to_string());
    }

    transaction
        .commit()
        .map_err(|error| format!("Could not commit delete transaction: {error}"))
}

pub fn update_notes(
    connection: &Connection,
    meeting_id: &str,
    content: &str,
) -> Result<MeetingDetail, String> {
    let now = Utc::now().to_rfc3339();

    connection
        .execute(
            "INSERT INTO notes (id, meeting_id, content, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?4)
             ON CONFLICT(meeting_id) DO UPDATE SET
                content = excluded.content,
                updated_at = excluded.updated_at",
            params![Uuid::new_v4().to_string(), meeting_id, content, now],
        )
        .map_err(|error| format!("Could not save notes: {error}"))?;

    get_meeting(connection, meeting_id)
}

pub fn update_meeting_title(
    connection: &Connection,
    meeting_id: &str,
    title: &str,
) -> Result<MeetingDetail, String> {
    let updated_count = connection
        .execute(
            "UPDATE meetings SET title = ?1 WHERE id = ?2",
            params![title, meeting_id],
        )
        .map_err(|error| format!("Could not update meeting title: {error}"))?;

    if updated_count == 0 {
        return Err("Meeting was not found".to_string());
    }

    get_meeting(connection, meeting_id)
}

pub fn save_generated_notes(
    connection: &Connection,
    meeting_id: &str,
    content: &str,
) -> Result<MeetingDetail, String> {
    let now = Utc::now().to_rfc3339();
    let transaction = connection
        .unchecked_transaction()
        .map_err(|error| format!("Could not start notes transaction: {error}"))?;

    transaction
        .execute(
            "INSERT INTO notes (id, meeting_id, content, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?4)
             ON CONFLICT(meeting_id) DO UPDATE SET
                content = excluded.content,
                updated_at = excluded.updated_at",
            params![Uuid::new_v4().to_string(), meeting_id, content, now],
        )
        .map_err(|error| format!("Could not save notes: {error}"))?;

    transaction
        .execute(
            "UPDATE meetings SET status = 'complete' WHERE id = ?1",
            params![meeting_id],
        )
        .map_err(|error| format!("Could not mark meeting as complete: {error}"))?;

    transaction
        .commit()
        .map_err(|error| format!("Could not commit notes transaction: {error}"))?;

    get_meeting(connection, meeting_id)
}

pub fn mark_recording_started(
    connection: &Connection,
    meeting_id: &str,
    audio_path: &str,
) -> Result<MeetingDetail, String> {
    let now = Utc::now().to_rfc3339();

    let transaction = connection
        .unchecked_transaction()
        .map_err(|error| format!("Could not start recording transaction: {error}"))?;

    let updated_count = transaction
        .execute(
            "UPDATE meetings
             SET started_at = ?1,
                 ended_at = NULL,
                 status = 'recording',
                 audio_path = ?2,
                 duration_seconds = NULL
             WHERE id = ?3",
            params![now, audio_path, meeting_id],
        )
        .map_err(|error| format!("Could not mark recording as started: {error}"))?;

    if updated_count == 0 {
        return Err("Meeting was not found".to_string());
    }

    transaction
        .execute(
            "DELETE FROM notes WHERE meeting_id = ?1",
            params![meeting_id],
        )
        .map_err(|error| format!("Could not clear meeting notes: {error}"))?;

    transaction
        .execute(
            "DELETE FROM transcript_words WHERE meeting_id = ?1",
            params![meeting_id],
        )
        .map_err(|error| format!("Could not clear meeting transcript words: {error}"))?;

    transaction
        .execute(
            "DELETE FROM transcript_segments WHERE meeting_id = ?1",
            params![meeting_id],
        )
        .map_err(|error| format!("Could not clear meeting transcript segments: {error}"))?;

    transaction
        .execute(
            "DELETE FROM transcripts WHERE meeting_id = ?1",
            params![meeting_id],
        )
        .map_err(|error| format!("Could not clear meeting transcript: {error}"))?;

    transaction
        .commit()
        .map_err(|error| format!("Could not commit recording transaction: {error}"))?;

    get_meeting(connection, meeting_id)
}

pub fn mark_recording_stopped(
    connection: &Connection,
    meeting_id: &str,
    audio_path: &str,
    duration_seconds: i64,
) -> Result<MeetingDetail, String> {
    let now = Utc::now().to_rfc3339();

    let updated_count = connection
        .execute(
            "UPDATE meetings
             SET ended_at = ?1,
                 status = CASE
                    WHEN EXISTS (
                        SELECT 1 FROM transcripts
                        WHERE meeting_id = ?4 AND TRIM(text) <> ''
                    ) THEN 'transcribed'
                    ELSE 'recorded'
                 END,
                 audio_path = ?2,
                 duration_seconds = ?3
              WHERE id = ?4",
            params![now, audio_path, duration_seconds, meeting_id],
        )
        .map_err(|error| format!("Could not mark recording as stopped: {error}"))?;

    if updated_count == 0 {
        return Err("Meeting was not found".to_string());
    }

    get_meeting(connection, meeting_id)
}

pub fn recover_stale_recording(
    connection: &Connection,
    meeting_id: &str,
) -> Result<MeetingDetail, String> {
    let now = Utc::now().to_rfc3339();

    let updated_count = connection
        .execute(
            "UPDATE meetings
             SET ended_at = ?1,
                 status = CASE WHEN audio_path IS NULL THEN 'draft' ELSE 'recorded' END,
                 duration_seconds = COALESCE(duration_seconds, 0)
             WHERE id = ?2 AND status = 'recording'",
            params![now, meeting_id],
        )
        .map_err(|error| format!("Could not recover stale recording: {error}"))?;

    if updated_count == 0 {
        return Err("Meeting was not found".to_string());
    }

    get_meeting(connection, meeting_id)
}

pub fn save_transcript(
    connection: &Connection,
    meeting_id: &str,
    text: &str,
    provider: &str,
    model: &str,
) -> Result<MeetingDetail, String> {
    let now = Utc::now().to_rfc3339();

    let transaction = connection
        .unchecked_transaction()
        .map_err(|error| format!("Could not start transcript transaction: {error}"))?;

    transaction
        .execute(
            "DELETE FROM transcript_words WHERE meeting_id = ?1",
            params![meeting_id],
        )
        .map_err(|error| format!("Could not clear transcript words: {error}"))?;

    transaction
        .execute(
            "DELETE FROM transcript_segments WHERE meeting_id = ?1",
            params![meeting_id],
        )
        .map_err(|error| format!("Could not clear transcript segments: {error}"))?;

    transaction
        .execute(
            "INSERT INTO transcripts (id, meeting_id, text, provider, model, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(meeting_id) DO UPDATE SET
                text = excluded.text,
                provider = excluded.provider,
                model = excluded.model,
                created_at = excluded.created_at",
            params![
                Uuid::new_v4().to_string(),
                meeting_id,
                text,
                provider,
                model,
                now
            ],
        )
        .map_err(|error| format!("Could not save transcript: {error}"))?;

    let updated_count = transaction
        .execute(
            "UPDATE meetings SET status = 'transcribed' WHERE id = ?1",
            params![meeting_id],
        )
        .map_err(|error| format!("Could not mark meeting as transcribed: {error}"))?;

    if updated_count == 0 {
        return Err("Meeting was not found".to_string());
    }

    transaction
        .commit()
        .map_err(|error| format!("Could not commit transcript transaction: {error}"))?;

    get_meeting(connection, meeting_id)
}

pub struct FinalTranscriptSegment<'a> {
    pub segment_index: i64,
    pub audio_path: &'a str,
    pub text: &'a str,
    pub speaker: Option<&'a str>,
    pub provider: &'a str,
    pub model: &'a str,
    pub offset_seconds: f64,
    pub duration_seconds: f64,
}

pub struct FinalTranscriptWord<'a> {
    pub segment_index: Option<i64>,
    pub word_index: i64,
    pub word: &'a str,
    pub speaker: Option<&'a str>,
    pub start_seconds: f64,
    pub end_seconds: f64,
    pub score: Option<f64>,
}

pub fn save_transcript_with_segments(
    connection: &Connection,
    meeting_id: &str,
    text: &str,
    provider: &str,
    model: &str,
    segments: &[FinalTranscriptSegment<'_>],
    words: &[FinalTranscriptWord<'_>],
) -> Result<MeetingDetail, String> {
    let now = Utc::now().to_rfc3339();
    let transaction = connection
        .unchecked_transaction()
        .map_err(|error| format!("Could not start structured transcript transaction: {error}"))?;

    transaction
        .execute(
            "DELETE FROM transcript_segments WHERE meeting_id = ?1",
            params![meeting_id],
        )
        .map_err(|error| format!("Could not clear transcript segments: {error}"))?;

    transaction
        .execute(
            "DELETE FROM transcript_words WHERE meeting_id = ?1",
            params![meeting_id],
        )
        .map_err(|error| format!("Could not clear transcript words: {error}"))?;

    for segment in segments {
        transaction
            .execute(
                "INSERT INTO transcript_segments (
                    id, meeting_id, segment_index, audio_path, text, speaker, provider, model,
                    offset_seconds, duration_seconds, status, error, created_at, completed_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'complete', NULL, ?11, ?11)",
                params![
                    Uuid::new_v4().to_string(),
                    meeting_id,
                    segment.segment_index,
                    segment.audio_path,
                    segment.text,
                    segment.speaker,
                    segment.provider,
                    segment.model,
                    segment.offset_seconds,
                    segment.duration_seconds,
                    now
                ],
            )
            .map_err(|error| format!("Could not save structured transcript segment: {error}"))?;
    }

    for word in words {
        transaction
            .execute(
                "INSERT INTO transcript_words (
                    id, meeting_id, segment_index, word_index, word, speaker,
                    start_seconds, end_seconds, score, created_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    Uuid::new_v4().to_string(),
                    meeting_id,
                    word.segment_index,
                    word.word_index,
                    word.word,
                    word.speaker,
                    word.start_seconds,
                    word.end_seconds,
                    word.score,
                    now
                ],
            )
            .map_err(|error| format!("Could not save structured transcript word: {error}"))?;
    }

    transaction
        .execute(
            "INSERT INTO transcripts (id, meeting_id, text, provider, model, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(meeting_id) DO UPDATE SET
                text = excluded.text,
                provider = excluded.provider,
                model = excluded.model,
                created_at = excluded.created_at",
            params![
                Uuid::new_v4().to_string(),
                meeting_id,
                text,
                provider,
                model,
                now
            ],
        )
        .map_err(|error| format!("Could not save structured transcript: {error}"))?;

    let updated_count = transaction
        .execute(
            "UPDATE meetings SET status = 'transcribed' WHERE id = ?1",
            params![meeting_id],
        )
        .map_err(|error| format!("Could not mark meeting as transcribed: {error}"))?;

    if updated_count == 0 {
        return Err("Meeting was not found".to_string());
    }

    transaction
        .commit()
        .map_err(|error| format!("Could not commit structured transcript transaction: {error}"))?;

    get_meeting(connection, meeting_id)
}

fn list_transcript_segments(
    connection: &Connection,
    meeting_id: &str,
) -> Result<Vec<TranscriptSegmentDetail>, String> {
    let mut statement = connection
        .prepare(
            "SELECT segment_index, offset_seconds, duration_seconds, speaker, COALESCE(text, '')
             FROM transcript_segments
             WHERE meeting_id = ?1 AND status = 'complete' AND TRIM(COALESCE(text, '')) <> ''
             ORDER BY segment_index ASC",
        )
        .map_err(|error| format!("Could not prepare transcript segments: {error}"))?;

    let rows = statement
        .query_map(params![meeting_id], |row| {
            Ok(TranscriptSegmentDetail {
                index: row.get(0)?,
                start_seconds: row.get(1)?,
                duration_seconds: row.get(2)?,
                speaker: row.get(3)?,
                text: row.get(4)?,
            })
        })
        .map_err(|error| format!("Could not read transcript segments: {error}"))?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("Could not parse transcript segments: {error}"))
}

#[cfg(test)]
mod tests {
    use super::schema::{configure_connection, migrate};
    use super::*;

    fn test_connection() -> Connection {
        let connection = Connection::open_in_memory().expect("open in-memory database");
        configure_connection(&connection).expect("configure database");
        migrate(&connection).expect("migrate database");
        connection
    }

    #[test]
    fn migrate_creates_required_tables() {
        let connection = test_connection();

        for table_name in ["meetings", "transcripts", "notes"] {
            let count: i64 = connection
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                    params![table_name],
                    |row| row.get(0),
                )
                .expect("query table count");

            assert_eq!(count, 1, "expected {table_name} table to exist");
        }
    }

    #[test]
    fn create_meeting_stores_draft_meeting() {
        let connection = test_connection();

        let meeting = create_meeting(&connection, "Planning").expect("create meeting");

        assert_eq!(meeting.title, "Planning");
        assert_eq!(meeting.status, MeetingStatus::Draft);
        assert!(meeting.started_at.is_none());
        assert!(meeting.ended_at.is_none());
        assert!(meeting.audio_path.is_none());
        assert!(meeting.duration_seconds.is_none());
        assert!(meeting.transcript.is_none());
        assert!(meeting.notes.is_none());
    }

    #[test]
    fn list_meetings_orders_newest_first() {
        let connection = test_connection();

        connection
            .execute(
                "INSERT INTO meetings (id, title, created_at, status)
                 VALUES (?1, ?2, ?3, 'draft'), (?4, ?5, ?6, 'draft')",
                params![
                    "older-id",
                    "Older",
                    "2024-01-01T00:00:00Z",
                    "newer-id",
                    "Newer",
                    "2024-01-02T00:00:00Z",
                ],
            )
            .expect("insert meetings");

        let meetings = list_meetings(&connection).expect("list meetings");

        assert_eq!(meetings.len(), 2);
        assert_eq!(meetings[0].id, "newer-id");
        assert_eq!(meetings[1].id, "older-id");
    }

    #[test]
    fn update_notes_inserts_then_updates_content() {
        let connection = test_connection();
        let meeting = create_meeting(&connection, "Notes").expect("create meeting");

        let meeting =
            update_notes(&connection, &meeting.id, "first version").expect("insert notes");
        assert_eq!(meeting.notes.as_deref(), Some("first version"));

        let meeting =
            update_notes(&connection, &meeting.id, "second version").expect("update notes");
        assert_eq!(meeting.notes.as_deref(), Some("second version"));

        let note_count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM notes WHERE meeting_id = ?1",
                params![meeting.id],
                |row| row.get(0),
            )
            .expect("count notes");
        assert_eq!(note_count, 1);
    }

    #[test]
    fn update_meeting_title_changes_title() {
        let connection = test_connection();
        let meeting = create_meeting(&connection, "Original title").expect("create meeting");

        let meeting = update_meeting_title(&connection, &meeting.id, "Updated title")
            .expect("update meeting title");

        assert_eq!(meeting.title, "Updated title");
    }

    #[test]
    fn mark_recording_started_updates_meeting_recording_state() {
        let connection = test_connection();
        let meeting = create_meeting(&connection, "Recording").expect("create meeting");

        let meeting = mark_recording_started(&connection, &meeting.id, "/tmp/audio.wav")
            .expect("mark recording started");

        assert_eq!(meeting.status, MeetingStatus::Recording);
        assert_eq!(meeting.audio_path.as_deref(), Some("/tmp/audio.wav"));
        assert!(meeting.started_at.is_some());
        assert!(meeting.ended_at.is_none());
        assert!(meeting.duration_seconds.is_none());
    }

    #[test]
    fn mark_recording_started_clears_transcript_and_notes() {
        let connection = test_connection();
        let meeting = create_meeting(&connection, "Recording").expect("create meeting");
        save_transcript(
            &connection,
            &meeting.id,
            "old transcript",
            "openai",
            "model",
        )
        .expect("save transcript");
        update_notes(&connection, &meeting.id, "old notes").expect("save notes");

        let meeting = mark_recording_started(&connection, &meeting.id, "/tmp/new.wav")
            .expect("mark recording started");

        assert_eq!(meeting.status, MeetingStatus::Recording);
        assert!(meeting.transcript.is_none());
        assert!(meeting.notes.is_none());

        let child_count: i64 = connection
            .query_row(
                "SELECT
                    (SELECT COUNT(*) FROM notes WHERE meeting_id = ?1) +
                    (SELECT COUNT(*) FROM transcripts WHERE meeting_id = ?1)",
                params![meeting.id],
                |row| row.get(0),
            )
            .expect("count child rows");
        assert_eq!(child_count, 0);
    }

    #[test]
    fn mark_recording_stopped_updates_meeting_recorded_state() {
        let connection = test_connection();
        let meeting = create_meeting(&connection, "Recording").expect("create meeting");
        let meeting = mark_recording_started(&connection, &meeting.id, "/tmp/old.wav")
            .expect("mark recording started");

        let meeting = mark_recording_stopped(&connection, &meeting.id, "/tmp/final.wav", 42)
            .expect("mark recording stopped");

        assert_eq!(meeting.status, MeetingStatus::Recorded);
        assert_eq!(meeting.audio_path.as_deref(), Some("/tmp/final.wav"));
        assert_eq!(meeting.duration_seconds, Some(42));
        assert!(meeting.started_at.is_some());
        assert!(meeting.ended_at.is_some());
    }

    #[test]
    fn recover_stale_recording_marks_audio_recording_as_recorded() {
        let connection = test_connection();
        let meeting = create_meeting(&connection, "Recording").expect("create meeting");
        mark_recording_started(&connection, &meeting.id, "/tmp/stale.wav")
            .expect("mark recording started");

        let meeting = recover_stale_recording(&connection, &meeting.id).expect("recover recording");

        assert_eq!(meeting.status, MeetingStatus::Recorded);
        assert_eq!(meeting.audio_path.as_deref(), Some("/tmp/stale.wav"));
        assert_eq!(meeting.duration_seconds, Some(0));
        assert!(meeting.ended_at.is_some());
    }

    #[test]
    fn save_generated_notes_marks_meeting_complete() {
        let connection = test_connection();
        let meeting = create_meeting(&connection, "Notes").expect("create meeting");

        let meeting = save_generated_notes(&connection, &meeting.id, "## Summary\n- Done")
            .expect("save generated notes");

        assert_eq!(meeting.status, MeetingStatus::Complete);
        assert_eq!(meeting.notes.as_deref(), Some("## Summary\n- Done"));
    }

    #[test]
    fn delete_meeting_removes_meeting_and_children() {
        let connection = test_connection();
        let meeting = create_meeting(&connection, "Delete me").expect("create meeting");
        update_notes(&connection, &meeting.id, "notes").expect("save notes");
        save_transcript(&connection, &meeting.id, "transcript", "openai", "model")
            .expect("save transcript");

        delete_meeting(&connection, &meeting.id).expect("delete meeting");

        assert!(get_meeting(&connection, &meeting.id).is_err());

        let child_count: i64 = connection
            .query_row(
                "SELECT
                    (SELECT COUNT(*) FROM notes WHERE meeting_id = ?1) +
                    (SELECT COUNT(*) FROM transcripts WHERE meeting_id = ?1)",
                params![meeting.id],
                |row| row.get(0),
            )
            .expect("count child rows");
        assert_eq!(child_count, 0);
    }

    #[test]
    fn delete_meeting_errors_when_missing() {
        let connection = test_connection();

        let error = delete_meeting(&connection, "missing-id").expect_err("missing meeting fails");

        assert_eq!(error, "Meeting was not found");
    }
}
