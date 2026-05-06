# Notes

A Linux-first desktop meeting notes app built with Tauri, React, TypeScript, and Rust.

The app records microphone audio locally, transcribes recordings with OpenAI, and generates structured meeting notes from the transcript.

## Features

- Create and manage local meetings
- Record microphone audio to WAV
- Transcribe recordings with OpenAI
- Generate structured meeting notes
- Edit and save notes
- Export notes, transcripts, and audio files
- Store meeting data locally with SQLite

## Tech Stack

- Tauri v2
- Rust
- React 19
- TypeScript
- Vite
- SQLite
- OpenAI transcription and notes generation

## Setup

Install dependencies:

```bash
npm install
```

Create an environment file:

```bash
cp .env.example .env
```

Add your OpenAI API key to `.env`:

```bash
OPENAI_API_KEY=sk-...
```

## Running

Run the desktop app:

```bash
make run
```

Or run Tauri directly:

```bash
npm run tauri dev
```

For web-only frontend development:

```bash
make web
```

The web-only mode does not exercise Tauri commands.

## Workflow

```text
New Meeting
-> Record
-> Stop
-> Transcribe
-> Generate Notes
-> Edit Notes
-> Save or Export
```

## Inspiration

This project was inspired by Quinua and Granola.

The main goal was to test out building with Tauri and explore what a small, local-first desktop app could look like. I have more plans to continue experimenting with Tauri, and that exploration was the primary focus of this project.

## Checks

Run the full verification command:

```bash
npm run check
```
