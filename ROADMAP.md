# Roadmap

Current product direction for My Note Taker, updated after the recent build-out of recording, transcription, notes, exports, and settings.

## Completed Since Last Update

- Local meeting lifecycle: create, list, select, rename, and delete meetings.
- SQLite-backed local persistence for meetings, transcripts, notes, statuses, durations, and recording metadata.
- Microphone recording to local WAV files through the Tauri/Rust backend.
- Audio input settings with device enumeration, selected microphone display, and refresh support.
- OpenAI transcription for recorded meetings, including manual re-transcription.
- Background transcription after stopping a recording, with frontend status updates from Tauri events.
- Transcription model selection for `gpt-4o-transcribe`, `gpt-4o-transcribe-diarize`, and `whisper-1`.
- Audio preprocessing for transcription, including mono conversion, resampling, chunking, cleanup, retry handling, and quality diagnostics.
- Speaker-aware transcript display for diarized transcripts, including timestamps, speaker labels, speaker theming, and transcript search.
- Structured OpenAI meeting notes generation from transcripts.
- Editable notes with save support and protection against losing unsaved edits when switching meetings.
- Markdown notes preview with an edit/preview toggle and support for headings, paragraphs, ordered and unordered lists, checklists, bold text, and inline code.
- Export menu for copying notes, exporting notes as Markdown, downloading transcript text, and downloading the recorded audio file.

## Next Priorities

### 1. Speaker Label Editing

Speaker-label generation and display are in place for diarized transcripts. The next step is making those labels user-editable and persistent.

- Allow users to rename detected speakers after transcription.
- Apply renamed speakers across the current transcript display.
- Preserve renamed speaker labels in transcript and notes exports.
- Decide whether speaker labels should be stored as structured metadata or rewritten into transcript text.

### 2. Persist User Settings

Settings are currently held in frontend state for the running session. Persist them so the app reopens with the user's preferred defaults.

- Save selected microphone preference when possible.
- Save selected transcription model.
- Handle missing or renamed input devices gracefully on startup.
- Consider storing future note-template preferences alongside these settings.

### 3. Calendar View With Outlook Integration

Add a calendar-based workflow for browsing meetings and connecting recordings/notes to scheduled events.

- Create a calendar view for past and upcoming meetings.
- Connect to Outlook Calendar for event import.
- Associate recordings, transcripts, and generated notes with calendar events.
- Support manual meeting creation when no calendar event exists.

### 4. Live Transcription

Provide real-time transcription while a meeting is being recorded.

- Stream partial transcript text during active recording.
- Clearly distinguish draft live text from finalized transcript text.
- Update the transcript after recording completes with the final processed result.
- Handle network/API failures without interrupting local recording.

### 5. Custom Meeting Notes Format

Generated notes now use a fixed structured Markdown format. Add user-configurable formats so different meeting types can produce different outputs.

- Add configurable note templates.
- Support sections such as summary, decisions, action items, blockers, risks, and follow-ups.
- Let users save a preferred default format.
- Apply the selected format when generating or regenerating notes.

### 6. Richer Markdown Support

The notes preview now supports a basic Markdown subset. Expand it to cover more of the formatting users may expect from generated or manually edited notes.

- Support links, tables, blockquotes, horizontal rules, and fenced code blocks.
- Improve nested list handling.
- Keep exported Markdown syntax unchanged.
- Consider replacing the lightweight parser with a focused Markdown library if preview behavior grows more complex.

### 7. App Hardening

Continue improving reliability around the local-first desktop workflow.

- Add clearer empty/error states for missing API keys, missing microphones, silent recordings, and failed exports.
- Expand Rust tests around export path safety, transcription model validation, and settings persistence.
- Add frontend-level tests if the UI state machine becomes harder to verify manually.
- Review long-recording behavior across large files and slower networks.
