import { invoke } from '@tauri-apps/api/core';

export type MeetingStatus = 'draft' | 'ready' | 'recording' | 'recorded' | 'transcribed' | 'complete';

export type MeetingSummary = {
  id: string;
  title: string;
  createdAt: string;
  status: MeetingStatus;
  durationSeconds: number | null;
};

export type MeetingDetail = MeetingSummary & {
  startedAt: string | null;
  endedAt: string | null;
  audioPath: string | null;
  transcript: string | null;
  transcriptSegments: TranscriptSegmentDetail[];
  notes: string | null;
};

export type TranscriptSegmentDetail = {
  index: number;
  startSeconds: number;
  durationSeconds: number | null;
  speaker: string | null;
  text: string;
};

export type InputDeviceInfo = {
  name: string;
  isDefault: boolean;
  defaultConfig: InputDeviceConfig | null;
  error: string | null;
};

export type InputDeviceConfig = {
  sampleFormat: string;
  channels: number;
  sampleRate: number;
};

export type WhisperXStatus = {
  installed: boolean;
  managedCommand: string;
  activeCommand: string;
  version: string | null;
  error: string | null;
};

export type WhisperXSetupProgressEvent = {
  phase: string;
  message: string;
  done: boolean;
  success: boolean;
  error: string | null;
};

export type TranscriptionStartedEvent = {
  meetingId: string;
};

export type TranscriptionCompleteEvent = {
  meetingId: string;
  success: boolean;
  error: string | null;
};

export type TranscriptionModel =
  | 'whisperx'
  | 'gpt-4o-transcribe'
  | 'gpt-4o-transcribe-diarize'
  | 'whisper-1';

export type WhisperXDevice = 'cpu' | 'cuda';

export function listInputDevices() {
  return invoke<InputDeviceInfo[]>('list_input_devices');
}

export function checkWhisperXStatus() {
  return invoke<WhisperXStatus>('check_whisperx_status');
}

export function setupWhisperX() {
  return invoke<WhisperXStatus>('setup_whisperx');
}

export function listMeetings() {
  return invoke<MeetingSummary[]>('list_meetings');
}

export function getMeeting(meetingId: string) {
  return invoke<MeetingDetail>('get_meeting', { meetingId });
}

export function createMeeting(title: string) {
  return invoke<MeetingDetail>('create_meeting', { title });
}

export function updateNotes(meetingId: string, content: string) {
  return invoke<MeetingDetail>('update_notes', { meetingId, content });
}

export function updateMeetingTitle(meetingId: string, title: string) {
  return invoke<MeetingDetail>('update_meeting_title', { meetingId, title });
}

export function deleteMeeting(meetingId: string) {
  return invoke<void>('delete_meeting', { meetingId });
}

export function startRecording(
  meetingId: string,
  deviceName: string | null,
) {
  return invoke<MeetingDetail>('start_recording', { meetingId, deviceName });
}

export function stopRecording(
  meetingId: string,
  model: TranscriptionModel,
  prompt: string | null,
  whisperxDevice: WhisperXDevice,
) {
  return invoke<MeetingDetail>('stop_recording', { meetingId, model, prompt, whisperxDevice });
}

export function transcribeMeeting(
  meetingId: string,
  model: TranscriptionModel,
  prompt: string | null,
  whisperxDevice: WhisperXDevice,
) {
  return invoke<MeetingDetail>('transcribe_meeting', { meetingId, model, prompt, whisperxDevice });
}

export function generateNotes(meetingId: string) {
  return invoke<MeetingDetail>('generate_notes', { meetingId });
}

export function saveNotesMarkdown(meetingId: string, content: string) {
  return invoke<string>('save_notes_markdown', { meetingId, content });
}

export function saveTranscriptText(meetingId: string) {
  return invoke<string>('save_transcript_text', { meetingId });
}

export function saveAudioFile(meetingId: string) {
  return invoke<string>('save_audio_file', { meetingId });
}
