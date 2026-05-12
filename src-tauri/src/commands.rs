use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::MutexGuard,
};

use rusqlite::Connection;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::{
    audio::{InputDeviceInfo, RecordingState},
    db::{
        AppState, FinalTranscriptSegment, FinalTranscriptWord, MeetingDetail, MeetingStatus,
        MeetingSummary,
    },
    error::{AppError, AppResult},
};

const TRANSCRIPTION_STARTED_EVENT: &str = "transcription-started";
const TRANSCRIPTION_COMPLETE_EVENT: &str = "transcription-complete";
const WHISPERX_MODEL_ID: &str = "whisperx";

enum TranscriptionOutput {
    Plain(String),
    Structured {
        text: String,
        segments: Vec<crate::whisperx::TranscriptSegment>,
        words: Vec<crate::whisperx::TranscriptWord>,
    },
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptionStartedEvent {
    pub meeting_id: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptionCompleteEvent {
    pub meeting_id: String,
    pub success: bool,
    pub error: Option<String>,
}

#[tauri::command]
pub fn list_input_devices() -> AppResult<Vec<InputDeviceInfo>> {
    crate::audio::list_input_devices().map_err(AppError::from)
}

fn lock_db(state: &AppState) -> AppResult<MutexGuard<'_, Connection>> {
    state
        .db
        .lock()
        .map_err(|_| AppError::from("Database connection is unavailable"))
}

struct TranscriptionLease {
    state: AppState,
    meeting_id: String,
}

impl Drop for TranscriptionLease {
    fn drop(&mut self) {
        if let Ok(mut active_transcriptions) = self.state.active_transcriptions.lock() {
            active_transcriptions.remove(&self.meeting_id);
        }
    }
}

fn acquire_transcription(state: &AppState, meeting_id: &str) -> AppResult<TranscriptionLease> {
    let mut active_transcriptions = state
        .active_transcriptions
        .lock()
        .map_err(|_| AppError::from("Transcription state is unavailable"))?;

    if !active_transcriptions.insert(meeting_id.to_string()) {
        return Err("Transcription is already in progress for this meeting".into());
    }

    Ok(TranscriptionLease {
        state: state.clone(),
        meeting_id: meeting_id.to_string(),
    })
}

fn is_whisperx_model(model: &str) -> bool {
    model.trim() == WHISPERX_MODEL_ID
}

async fn transcribe_audio_for_model(
    app: Option<&AppHandle>,
    audio_path: &str,
    model: &str,
    prompt: Option<&str>,
    whisperx_device: Option<&str>,
) -> Result<TranscriptionOutput, String> {
    if is_whisperx_model(model) {
        let managed_command = match app {
            Some(app) => crate::whisperx::managed_command(app)?,
            None => None,
        };
        let result = crate::whisperx::transcribe_audio(
            audio_path,
            prompt,
            managed_command,
            crate::whisperx::WhisperXOptions {
                device: whisperx_device.map(str::to_string),
            },
        )
        .await?;
        Ok(TranscriptionOutput::Structured {
            text: result.text,
            segments: result.segments,
            words: result.words,
        })
    } else {
        crate::openai::transcribe_audio(audio_path, model, prompt)
            .await
            .map(TranscriptionOutput::Plain)
    }
}

#[tauri::command]
pub async fn check_whisperx_status(app: AppHandle) -> AppResult<crate::whisperx::WhisperXStatus> {
    crate::whisperx::check_status(app)
        .await
        .map_err(AppError::from)
}

#[tauri::command]
pub async fn setup_whisperx(app: AppHandle) -> AppResult<crate::whisperx::WhisperXStatus> {
    crate::whisperx::setup(app).await.map_err(AppError::from)
}

fn save_transcription_output(
    db: &rusqlite::Connection,
    meeting_id: &str,
    audio_path: &str,
    model: &str,
    output: TranscriptionOutput,
) -> Result<MeetingDetail, String> {
    match output {
        TranscriptionOutput::Plain(transcript) => {
            crate::db::save_transcript(db, meeting_id, &transcript, "openai", model)
        }
        TranscriptionOutput::Structured {
            text,
            segments,
            words,
        } => {
            let db_segments = segments
                .iter()
                .enumerate()
                .map(|(index, segment)| FinalTranscriptSegment {
                    segment_index: index as i64 + 1,
                    audio_path,
                    text: &segment.text,
                    speaker: segment.speaker.as_deref(),
                    provider: "whisperx",
                    model,
                    offset_seconds: segment.start,
                    duration_seconds: (segment.end - segment.start).max(0.0),
                })
                .collect::<Vec<_>>();
            let db_words = words
                .iter()
                .enumerate()
                .map(|(index, word)| FinalTranscriptWord {
                    segment_index: segment_index_for_word(&segments, word.start),
                    word_index: index as i64 + 1,
                    word: &word.word,
                    speaker: word.speaker.as_deref(),
                    start_seconds: word.start,
                    end_seconds: word.end,
                    score: word.score,
                })
                .collect::<Vec<_>>();

            crate::db::save_transcript_with_segments(
                db,
                meeting_id,
                &text,
                "whisperx",
                model,
                &db_segments,
                &db_words,
            )
        }
    }
}

fn segment_index_for_word(
    segments: &[crate::whisperx::TranscriptSegment],
    start: f64,
) -> Option<i64> {
    segments
        .iter()
        .position(|segment| start >= segment.start && start <= segment.end)
        .map(|index| index as i64 + 1)
}

#[tauri::command]
pub fn list_meetings(state: State<'_, AppState>) -> AppResult<Vec<MeetingSummary>> {
    let db = lock_db(state.inner())?;

    crate::db::list_meetings(&db).map_err(AppError::from)
}

#[tauri::command]
pub fn create_meeting(title: String, state: State<'_, AppState>) -> AppResult<MeetingDetail> {
    let clean_title = title.trim();

    if clean_title.is_empty() {
        return Err("Meeting title cannot be empty".into());
    }

    let db = lock_db(state.inner())?;

    crate::db::create_meeting(&db, clean_title).map_err(AppError::from)
}

#[tauri::command]
pub fn get_meeting(meeting_id: String, state: State<'_, AppState>) -> AppResult<MeetingDetail> {
    let db = lock_db(state.inner())?;

    crate::db::get_meeting(&db, &meeting_id).map_err(AppError::from)
}

#[tauri::command]
pub fn update_notes(
    meeting_id: String,
    content: String,
    state: State<'_, AppState>,
) -> AppResult<MeetingDetail> {
    let db = lock_db(state.inner())?;

    crate::db::update_notes(&db, &meeting_id, &content).map_err(AppError::from)
}

#[tauri::command]
pub fn update_meeting_title(
    meeting_id: String,
    title: String,
    state: State<'_, AppState>,
) -> AppResult<MeetingDetail> {
    let clean_title = title.trim();

    if clean_title.is_empty() {
        return Err("Meeting title cannot be empty".into());
    }

    let db = lock_db(state.inner())?;

    crate::db::update_meeting_title(&db, &meeting_id, clean_title).map_err(AppError::from)
}

#[tauri::command]
pub fn save_notes_markdown(
    meeting_id: String,
    content: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<String> {
    let title = {
        let db = lock_db(state.inner())?;
        crate::db::get_meeting(&db, &meeting_id)
            .map_err(AppError::from)?
            .title
    };

    let file_path = downloads_file_path(&app, &title, "notes", "md")?;
    std::fs::write(&file_path, content)
        .map_err(|error| AppError::from(format!("Could not save Markdown notes: {error}")))?;

    Ok(file_path.display().to_string())
}

#[tauri::command]
pub fn save_transcript_text(
    meeting_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<String> {
    let (title, transcript) = {
        let db = lock_db(state.inner())?;
        let meeting = crate::db::get_meeting(&db, &meeting_id).map_err(AppError::from)?;
        let transcript = meeting.transcript.ok_or_else(|| {
            AppError::from("Transcribe the meeting before downloading the transcript")
        })?;

        (meeting.title, transcript)
    };

    let file_path = downloads_file_path(&app, &title, "transcript", "txt")?;
    std::fs::write(&file_path, transcript)
        .map_err(|error| AppError::from(format!("Could not save transcript: {error}")))?;

    Ok(file_path.display().to_string())
}

#[tauri::command]
pub fn save_audio_file(
    meeting_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<String> {
    let (title, audio_path) = {
        let db = lock_db(state.inner())?;
        let meeting = crate::db::get_meeting(&db, &meeting_id).map_err(AppError::from)?;
        let audio_path = meeting
            .audio_path
            .ok_or_else(|| AppError::from("Record audio before downloading it"))?;

        (meeting.title, audio_path)
    };

    let audio_path = verified_recording_path(&app, &audio_path)?;
    let extension = audio_path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("wav");
    let file_path = downloads_file_path(&app, &title, "audio", extension)?;
    std::fs::copy(&audio_path, &file_path)
        .map_err(|error| AppError::from(format!("Could not copy audio file: {error}")))?;

    Ok(file_path.display().to_string())
}

#[tauri::command]
pub fn delete_meeting(
    meeting_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<()> {
    let audio_path = {
        let db = lock_db(state.inner())?;
        let meeting = crate::db::get_meeting(&db, &meeting_id).map_err(AppError::from)?;

        if meeting.status == MeetingStatus::Recording {
            return Err("Stop recording before deleting this meeting".into());
        }

        crate::db::delete_meeting(&db, &meeting_id).map_err(AppError::from)?;
        meeting.audio_path
    };

    if let Some(audio_path) = audio_path {
        match verified_recording_path(&app, &audio_path) {
            Ok(audio_path) => match std::fs::remove_file(&audio_path) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => {
                    return Err(AppError::from(format!(
                        "Meeting was deleted, but audio file could not be removed: {error}"
                    )))
                }
            },
            Err(error) => {
                eprintln!("Skipping unsafe or missing recording path during delete: {error}");
            }
        }
    }

    Ok(())
}

fn verified_recording_path(app: &AppHandle, audio_path: &str) -> AppResult<PathBuf> {
    let recordings_dir = app
        .path()
        .app_data_dir()
        .map_err(|error| AppError::from(format!("Could not resolve app data directory: {error}")))?
        .join("recordings");
    let recordings_dir = fs::canonicalize(&recordings_dir).map_err(|error| {
        AppError::from(format!("Could not verify recordings directory: {error}"))
    })?;
    let audio_path = fs::canonicalize(audio_path)
        .map_err(|error| AppError::from(format!("Could not verify recording file: {error}")))?;

    if !audio_path.starts_with(&recordings_dir) {
        return Err("Recording file is outside the app recordings directory".into());
    }

    Ok(audio_path)
}

fn downloads_file_path(
    app: &AppHandle,
    title: &str,
    suffix: &str,
    extension: &str,
) -> AppResult<PathBuf> {
    let downloads_dir = app.path().download_dir().map_err(|error| {
        AppError::from(format!("Could not resolve Downloads directory: {error}"))
    })?;
    let file_name = format!(
        "{}-{}.{}",
        sanitize_file_stem(title),
        sanitize_file_stem(suffix),
        sanitize_file_stem(extension)
    );

    Ok(available_file_path(downloads_dir.join(file_name)))
}

fn available_file_path(file_path: PathBuf) -> PathBuf {
    if !file_path.exists() {
        return file_path;
    }

    let parent = file_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default();
    let stem = file_path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("meeting");
    let extension = file_path.extension().and_then(|value| value.to_str());

    for index in 2.. {
        let file_name = match extension {
            Some(extension) => format!("{stem}-{index}.{extension}"),
            None => format!("{stem}-{index}"),
        };
        let candidate = parent.join(file_name);

        if !candidate.exists() {
            return candidate;
        }
    }

    unreachable!("unbounded export filename search should always return")
}

fn sanitize_file_stem(value: &str) -> String {
    let mut output = String::new();
    let mut previous_was_separator = false;

    for character in value.trim().chars() {
        if character.is_ascii_alphanumeric() {
            output.push(character.to_ascii_lowercase());
            previous_was_separator = false;
        } else if !previous_was_separator {
            output.push('-');
            previous_was_separator = true;
        }
    }

    let clean = output.trim_matches('-').to_string();

    if clean.is_empty() {
        "meeting".to_string()
    } else {
        clean
    }
}

#[tauri::command]
pub fn start_recording(
    meeting_id: String,
    device_name: Option<String>,
    app: AppHandle,
    app_state: State<'_, AppState>,
    recording_state: State<'_, RecordingState>,
) -> AppResult<MeetingDetail> {
    {
        let db = lock_db(app_state.inner())?;
        let meeting = crate::db::get_meeting(&db, &meeting_id).map_err(AppError::from)?;

        if meeting.status == MeetingStatus::Recording {
            return Err("This meeting is already recording".into());
        }
    }

    let recording =
        crate::audio::start_recording(&app, recording_state.inner(), &meeting_id, device_name)
            .map_err(AppError::from)?;

    let db = lock_db(app_state.inner())?;

    match crate::db::mark_recording_started(&db, &meeting_id, &recording.audio_path) {
        Ok(meeting) => Ok(meeting),
        Err(error) => {
            let _ = crate::audio::stop_recording(recording_state.inner(), &meeting_id);
            let _ = std::fs::remove_file(&recording.audio_path);
            Err(error.into())
        }
    }
}

#[tauri::command]
pub async fn stop_recording(
    meeting_id: String,
    model: String,
    prompt: Option<String>,
    whisperx_device: Option<String>,
    app: AppHandle,
    app_state: State<'_, AppState>,
    recording_state: State<'_, RecordingState>,
) -> AppResult<MeetingDetail> {
    let recording_state = recording_state.inner().clone();
    let stop_meeting_id = meeting_id.clone();
    let recording = match tauri::async_runtime::spawn_blocking(move || {
        crate::audio::stop_recording(&recording_state, &stop_meeting_id)
    })
    .await
    .map_err(|error| AppError::from(format!("Recording stop task failed: {error}")))?
    {
        Ok(recording) => recording,
        Err(error) if error == "No recording is currently in progress" => {
            let db = lock_db(app_state.inner())?;
            let meeting = crate::db::get_meeting(&db, &meeting_id).map_err(AppError::from)?;

            if meeting.status == MeetingStatus::Recording {
                return crate::db::recover_stale_recording(&db, &meeting_id)
                    .map_err(AppError::from);
            }

            return Err(error.into());
        }
        Err(error) => return Err(error.into()),
    };

    {
        let db = lock_db(app_state.inner())?;

        crate::db::mark_recording_stopped(
            &db,
            &meeting_id,
            &recording.audio_path,
            recording.duration_seconds,
        )
        .map_err(AppError::from)?;
    }

    let app_handle = app.clone();
    let state_clone = app_state.inner().clone();
    let audio_path = recording.audio_path.clone();
    let meeting_id_clone = meeting_id.clone();

    let transcription_lease = match acquire_transcription(&state_clone, &meeting_id_clone) {
        Ok(lease) => lease,
        Err(error) => {
            let db = lock_db(app_state.inner())?;
            eprintln!("Transcription already active after stop: {error}");
            return crate::db::get_meeting(&db, &meeting_id).map_err(AppError::from);
        }
    };

    let _ = app.emit(
        TRANSCRIPTION_STARTED_EVENT,
        TranscriptionStartedEvent {
            meeting_id: meeting_id.clone(),
        },
    );

    let transcription_model = model.clone();
    let transcription_prompt = prompt.clone();
    let transcription_whisperx_device = whisperx_device.clone();
    tauri::async_runtime::spawn(async move {
        let _transcription_lease = transcription_lease;
        match transcribe_audio_for_model(
            Some(&app_handle),
            &audio_path,
            &transcription_model,
            transcription_prompt.as_deref(),
            transcription_whisperx_device.as_deref(),
        )
        .await
        {
            Ok(output) => {
                let result = (|| -> AppResult<()> {
                    let db = lock_db(&state_clone)?;
                    save_transcription_output(
                        &db,
                        &meeting_id_clone,
                        &audio_path,
                        &transcription_model,
                        output,
                    )
                    .map_err(AppError::from)?;
                    Ok(())
                })();

                let (success, error) = match result {
                    Ok(()) => (true, None),
                    Err(err) => {
                        eprintln!("Could not save transcript after recording: {err}");
                        (false, Some(err.to_string()))
                    }
                };

                let _ = app_handle.emit(
                    TRANSCRIPTION_COMPLETE_EVENT,
                    TranscriptionCompleteEvent {
                        meeting_id: meeting_id_clone.clone(),
                        success,
                        error,
                    },
                );
            }
            Err(error) => {
                eprintln!("Final transcription after stop failed: {error}");
                let _ = app_handle.emit(
                    TRANSCRIPTION_COMPLETE_EVENT,
                    TranscriptionCompleteEvent {
                        meeting_id: meeting_id_clone.clone(),
                        success: false,
                        error: Some(error),
                    },
                );
            }
        }
    });

    let db = lock_db(app_state.inner())?;
    crate::db::get_meeting(&db, &meeting_id).map_err(AppError::from)
}

#[tauri::command]
pub async fn transcribe_meeting(
    meeting_id: String,
    model: String,
    prompt: Option<String>,
    whisperx_device: Option<String>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<MeetingDetail> {
    let audio_path = {
        let db = lock_db(state.inner())?;
        let meeting = crate::db::get_meeting(&db, &meeting_id).map_err(AppError::from)?;

        if meeting.status == MeetingStatus::Recording {
            return Err("Stop recording before transcribing this meeting".into());
        }

        meeting
            .audio_path
            .ok_or_else(|| AppError::from("Record audio before transcribing this meeting"))?
    };

    let _transcription_lease = acquire_transcription(state.inner(), &meeting_id)?;

    let output = transcribe_audio_for_model(
        Some(&app),
        &audio_path,
        &model,
        prompt.as_deref(),
        whisperx_device.as_deref(),
    )
    .await
    .map_err(AppError::from)?;

    let db = lock_db(state.inner())?;

    save_transcription_output(&db, &meeting_id, &audio_path, &model, output).map_err(AppError::from)
}

#[tauri::command]
pub async fn generate_notes(
    meeting_id: String,
    state: State<'_, AppState>,
) -> AppResult<MeetingDetail> {
    let (title, transcript) = {
        let db = lock_db(state.inner())?;
        let meeting = crate::db::get_meeting(&db, &meeting_id).map_err(AppError::from)?;
        let transcript = meeting
            .transcript
            .ok_or_else(|| AppError::from("Transcribe the meeting before generating notes"))?;

        (meeting.title, transcript)
    };

    let notes = crate::openai::generate_notes(&title, &transcript)
        .await
        .map_err(AppError::from)?;

    let db = lock_db(state.inner())?;

    crate::db::save_generated_notes(&db, &meeting_id, &notes).map_err(AppError::from)
}
