use std::{
    collections::HashSet,
    error::Error,
    fmt,
    sync::{Arc, Mutex},
};

use rusqlite::{types::Type, Connection};
use serde::Serialize;

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Mutex<Connection>>,
    pub active_transcriptions: Arc<Mutex<HashSet<String>>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MeetingStatus {
    Draft,
    Ready,
    Recording,
    Recorded,
    Transcribed,
    Complete,
}

impl TryFrom<String> for MeetingStatus {
    type Error = InvalidMeetingStatus;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        match value.as_str() {
            "draft" => Ok(Self::Draft),
            "ready" => Ok(Self::Ready),
            "recording" => Ok(Self::Recording),
            "recorded" => Ok(Self::Recorded),
            "transcribed" => Ok(Self::Transcribed),
            "complete" => Ok(Self::Complete),
            _ => Err(InvalidMeetingStatus(value)),
        }
    }
}

#[derive(Debug)]
pub struct InvalidMeetingStatus(String);

impl fmt::Display for InvalidMeetingStatus {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Invalid meeting status: {}", self.0)
    }
}

impl Error for InvalidMeetingStatus {}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingSummary {
    pub id: String,
    pub title: String,
    pub created_at: String,
    pub status: MeetingStatus,
    pub duration_seconds: Option<i64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingDetail {
    pub id: String,
    pub title: String,
    pub created_at: String,
    pub started_at: Option<String>,
    pub ended_at: Option<String>,
    pub status: MeetingStatus,
    pub audio_path: Option<String>,
    pub duration_seconds: Option<i64>,
    pub transcript: Option<String>,
    pub transcript_segments: Vec<TranscriptSegmentDetail>,
    pub notes: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptSegmentDetail {
    pub index: i64,
    pub start_seconds: f64,
    pub duration_seconds: Option<f64>,
    pub speaker: Option<String>,
    pub text: String,
}

pub(super) fn row_status(row: &rusqlite::Row<'_>, index: usize) -> rusqlite::Result<MeetingStatus> {
    let status: String = row.get(index)?;

    MeetingStatus::try_from(status).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(index, Type::Text, Box::new(error))
    })
}
