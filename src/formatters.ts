import type { MeetingDetail } from './tauriApi';

export type TranscriptMessage = {
  timestamp: string;
  speaker: string | null;
  text: string;
};

export function formatDate(value: string) {
  const date = new Date(value);

  if (Number.isNaN(date.getTime())) {
    return 'Unknown date';
  }

  return new Intl.DateTimeFormat(undefined, {
    dateStyle: 'medium',
    timeStyle: 'short',
  }).format(date);
}

export function formatDuration(seconds: number | null) {
  if (!seconds) {
    return 'Not recorded';
  }

  const minutes = Math.floor(seconds / 60);
  const remainingSeconds = seconds % 60;

  if (minutes === 0) {
    return `${remainingSeconds}s`;
  }

  return `${minutes}m ${remainingSeconds}s`;
}

export function formatTranscriptDisplay(transcript: string | null, isRecording: boolean) {
  const cleanTranscript = transcript?.trim();

  if (cleanTranscript) {
    return cleanTranscript;
  }

  return isRecording ? 'Recording audio. Transcript will be generated after you stop.' : 'No transcript yet.';
}

export function parseSpeakerTranscript(transcript: string | null): TranscriptMessage[] {
  const cleanTranscript = transcript?.trim();

  if (!cleanTranscript) {
    return [];
  }

  const messages: TranscriptMessage[] = [];
  const segmentPattern = /^\[(\d{2}:\d{2}(?::\d{2})?)]\s+([^:]+):\s*(.*)$/;

  for (const line of cleanTranscript.split('\n')) {
    const trimmedLine = line.trim();

    if (!trimmedLine) {
      continue;
    }

    const match = trimmedLine.match(segmentPattern);

    if (match) {
      messages.push({
        timestamp: match[1],
        speaker: match[2].trim(),
        text: match[3].trim(),
      });
      continue;
    }

    const previousMessage = messages[messages.length - 1];

    if (previousMessage) {
      previousMessage.text = `${previousMessage.text} ${trimmedLine}`.trim();
    }
  }

  return messages;
}

export function formatMeetingMarkdown(meeting: MeetingDetail, notes: string) {
  const parts = [
    `# ${meeting.title}`,
    '',
    `Date: ${formatDate(meeting.createdAt)}`,
    `Duration: ${formatDuration(meeting.durationSeconds)}`,
    '',
    '## Notes',
    '',
    notes.trim(),
  ];

  if (meeting.transcript?.trim()) {
    parts.push('', '## Transcript', '', meeting.transcript.trim());
  }

  return `${parts.join('\n')}\n`;
}
