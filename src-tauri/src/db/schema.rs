use std::{collections::HashSet, fs, sync::Arc};

use rusqlite::Connection;
use tauri::{AppHandle, Manager};

use super::models::AppState;

pub fn initialize(app: &AppHandle) -> Result<AppState, String> {
    let app_data_dir = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("Could not resolve app data directory: {error}"))?;

    fs::create_dir_all(&app_data_dir)
        .map_err(|error| format!("Could not create app data directory: {error}"))?;

    let db_path = app_data_dir.join("app.db");
    let connection = Connection::open(db_path)
        .map_err(|error| format!("Could not open local database: {error}"))?;

    configure_connection(&connection)?;
    migrate(&connection)?;

    Ok(AppState {
        db: Arc::new(std::sync::Mutex::new(connection)),
        active_transcriptions: Arc::new(std::sync::Mutex::new(HashSet::new())),
    })
}

pub(super) fn configure_connection(connection: &Connection) -> Result<(), String> {
    connection
        .execute_batch("PRAGMA foreign_keys = ON;")
        .map_err(|error| format!("Could not configure database connection: {error}"))
}

pub(super) fn migrate(connection: &Connection) -> Result<(), String> {
    connection
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS meetings (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                created_at TEXT NOT NULL,
                started_at TEXT,
                ended_at TEXT,
                status TEXT NOT NULL,
                audio_path TEXT,
                duration_seconds INTEGER
            );

            CREATE TABLE IF NOT EXISTS transcripts (
                id TEXT PRIMARY KEY,
                meeting_id TEXT NOT NULL UNIQUE,
                text TEXT NOT NULL,
                provider TEXT NOT NULL,
                model TEXT NOT NULL,
                created_at TEXT NOT NULL,
                FOREIGN KEY(meeting_id) REFERENCES meetings(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS transcript_segments (
                id TEXT PRIMARY KEY,
                meeting_id TEXT NOT NULL,
                segment_index INTEGER NOT NULL,
                audio_path TEXT NOT NULL,
                text TEXT,
                speaker TEXT,
                provider TEXT NOT NULL,
                model TEXT NOT NULL,
                offset_seconds REAL NOT NULL,
                duration_seconds REAL,
                status TEXT NOT NULL,
                error TEXT,
                created_at TEXT NOT NULL,
                completed_at TEXT,
                UNIQUE(meeting_id, segment_index),
                FOREIGN KEY(meeting_id) REFERENCES meetings(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS transcript_words (
                id TEXT PRIMARY KEY,
                meeting_id TEXT NOT NULL,
                segment_index INTEGER,
                word_index INTEGER NOT NULL,
                word TEXT NOT NULL,
                speaker TEXT,
                start_seconds REAL NOT NULL,
                end_seconds REAL NOT NULL,
                score REAL,
                created_at TEXT NOT NULL,
                UNIQUE(meeting_id, word_index),
                FOREIGN KEY(meeting_id) REFERENCES meetings(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS notes (
                id TEXT PRIMARY KEY,
                meeting_id TEXT NOT NULL UNIQUE,
                content TEXT NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                FOREIGN KEY(meeting_id) REFERENCES meetings(id) ON DELETE CASCADE
            );",
        )
        .map_err(|error| format!("Could not initialize database: {error}"))?;

    add_column_if_missing(connection, "transcript_segments", "speaker", "TEXT")?;

    Ok(())
}

fn add_column_if_missing(
    connection: &Connection,
    table_name: &str,
    column_name: &str,
    column_type: &str,
) -> Result<(), String> {
    let mut statement = connection
        .prepare(&format!("PRAGMA table_info({table_name})"))
        .map_err(|error| format!("Could not inspect {table_name}: {error}"))?;
    let columns = statement
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|error| format!("Could not read {table_name} columns: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("Could not parse {table_name} columns: {error}"))?;

    if columns.iter().any(|column| column == column_name) {
        return Ok(());
    }

    connection
        .execute(
            &format!("ALTER TABLE {table_name} ADD COLUMN {column_name} {column_type}"),
            [],
        )
        .map_err(|error| format!("Could not add {table_name}.{column_name}: {error}"))?;

    Ok(())
}
