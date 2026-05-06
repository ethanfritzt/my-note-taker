# AGENTS.md

## Commands
- Use npm; `package-lock.json` is the lockfile and `package.json` requires Node `^20.19.0 || >=22.12.0`.
- Setup is `npm install` then copy `.env.example` to `.env` and set `OPENAI_API_KEY` for transcription/notes calls.
- Desktop dev: `make run` or `npm run tauri dev`; Tauri starts Vite via `beforeDevCommand` on strict port `5173`.
- Web-only frontend dev: `make web` or `npm run dev`; this cannot exercise Tauri `invoke` commands by itself.
- Focused checks: `npm run typecheck` for TS, `cargo check --manifest-path src-tauri/Cargo.toml` for Rust, `cargo test --manifest-path src-tauri/Cargo.toml` for Rust tests.
- Full npm verification is `npm run check` (`typecheck -> build -> Rust tests`). `make check` is different: it runs the frontend build and `cargo check`, but not Rust tests.
- Production bundle: `make build` runs `npm run build` and then `npm run tauri build`; configured bundle targets are Linux `deb` and `rpm`.

## Architecture
- Frontend is a single React 19/Vite app under `src/`; `src/main.tsx` mounts `src/App.tsx`, which owns the app state and calls Tauri commands with `@tauri-apps/api/core` `invoke`.
- Tauri/Rust lives under `src-tauri/`; `src-tauri/src/lib.rs` registers every IPC command in `generate_handler!` and initializes app state.
- Rust modules are split by responsibility: `commands.rs` is the IPC boundary, `db.rs` owns SQLite schema/migrations and DB tests, `audio.rs` records microphone WAVs with `cpal`/`hound`, `openai.rs` calls OpenAI, and `transcription_audio.rs` normalizes/chunks WAVs for transcription.
- Adding or renaming a Tauri command requires updating both the Rust `#[tauri::command]` registration in `src-tauri/src/lib.rs` and the matching frontend `invoke` call/types.
- The frontend listens for `transcription-started` and `transcription-complete`; `stop_recording` returns after stopping audio but also spawns background transcription and emits those events.

## Data And Environment
- `.env` is loaded in Rust startup with `dotenvy::dotenv().ok()`, so OpenAI env vars are consumed by the Tauri process, not by Vite.
- Required secret: `OPENAI_API_KEY`. Optional transcription overrides in code are `OPENAI_TRANSCRIPTION_MODEL`, `OPENAI_TRANSCRIPTION_LANGUAGE`, and `OPENAI_TRANSCRIPTION_PROMPT`; blank or `auto` values are ignored.
- The local SQLite DB is created at Tauri `app_data_dir()/app.db`; recordings are stored under `app_data_dir()/recordings` as WAV files.
- Export commands write notes/transcripts/audio to the OS Downloads directory from Rust; they do not use frontend filesystem APIs.
- The Tauri capability currently grants only `core:default`; if frontend-side Tauri plugins/APIs are added, update `src-tauri/capabilities/default.json` intentionally.

## Testing Notes
- Rust unit tests are colocated inside modules, especially DB tests in `src-tauri/src/db.rs` and audio preprocessing tests in `src-tauri/src/transcription_audio.rs`/`openai.rs`.
- To run one Rust test, use Cargo’s filter, for example: `cargo test --manifest-path src-tauri/Cargo.toml save_generated_notes_marks_meeting_complete`.
- There is no configured JS test runner or lint script; do not invent `npm run lint` or `npm test` expectations beyond the existing Rust test alias.
