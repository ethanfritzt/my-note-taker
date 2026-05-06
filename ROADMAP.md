# Roadmap

Planned features to implement next for My Note Taker.

## 1. Speaker Labels In Transcripts

Add speaker identification to generated transcripts so meetings are easier to scan and reference.

- Detect and label speaker turns in transcripts.
- Display speaker names or generic labels such as `Speaker 1`, `Speaker 2`.
- Allow users to rename detected speakers after transcription.
- Preserve speaker labels when exporting transcripts and notes.

## 2. Calendar View With Outlook Integration

Add a calendar-based workflow for browsing meetings and connecting recordings/notes to scheduled events.

- Create a calendar view for past and upcoming meetings.
- Connect to Outlook Calendar for event import.
- Associate recordings, transcripts, and generated notes with calendar events.
- Support manual meeting creation when no calendar event exists.

## 3. Live Transcription

Provide real-time transcription while a meeting is being recorded.

- Stream partial transcript text during active recording.
- Clearly distinguish draft live text from finalized transcript text.
- Update the transcript after recording completes with the final processed result.
- Handle network/API failures without interrupting local recording.

## 4. Custom Meeting Notes Format

Allow users to define how generated meeting notes should be structured.

- Add configurable note templates.
- Support sections such as summary, decisions, action items, blockers, risks, and follow-ups.
- Let users save a preferred default format.
- Apply the selected format when generating or regenerating notes.

## 5. Markdown Preview For Meeting Notes

Render generated meeting notes as formatted Markdown instead of plain text for better readability.

- Add a rich Markdown preview pane for meeting notes.
- Support standard Markdown formatting (headings, lists, bold, links, code blocks, tables).
- Include a toggle between edit/source view and rendered preview.
- Preserve Markdown syntax when exporting or copying notes.
