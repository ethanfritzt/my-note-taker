mod audio;
mod commands;
mod db;
mod error;
mod openai;
mod transcription_audio;
mod whisperx;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    dotenvy::dotenv().ok();

    tauri::Builder::default()
        .setup(|app| {
            let state = db::initialize(app.handle()).map_err(std::io::Error::other)?;
            app.manage(state);
            app.manage(audio::RecordingState::default());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_input_devices,
            commands::check_whisperx_status,
            commands::setup_whisperx,
            commands::list_meetings,
            commands::create_meeting,
            commands::get_meeting,
            commands::update_notes,
            commands::update_meeting_title,
            commands::save_notes_markdown,
            commands::save_transcript_text,
            commands::save_audio_file,
            commands::delete_meeting,
            commands::start_recording,
            commands::stop_recording,
            commands::transcribe_meeting,
            commands::generate_notes,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
