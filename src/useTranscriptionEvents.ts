import { useEffect, type RefObject } from 'react';
import { listen } from '@tauri-apps/api/event';
import { TRANSCRIPTION_COMPLETE_EVENT, TRANSCRIPTION_STARTED_EVENT } from './events';
import type { TranscriptionCompleteEvent, TranscriptionStartedEvent } from './tauriApi';

type UseTranscriptionEventsOptions = {
  selectedMeetingIdRef: RefObject<string | null>;
  loadMeeting: (meetingId: string, options?: { preserveDirtyNotes?: boolean }) => void;
  loadMeetings: (nextSelectedId?: string) => void;
  setError: (error: string | null) => void;
  setIsTranscribing: (isTranscribing: boolean) => void;
};

export function useTranscriptionEvents({
  selectedMeetingIdRef,
  loadMeeting,
  loadMeetings,
  setError,
  setIsTranscribing,
}: UseTranscriptionEventsOptions) {
  useEffect(() => {
    let isMounted = true;
    let unlisten: (() => void) | null = null;

    void listen<TranscriptionStartedEvent>(TRANSCRIPTION_STARTED_EVENT, (event) => {
      if (selectedMeetingIdRef.current === event.payload.meetingId) {
        setIsTranscribing(true);
      }
    }).then((cleanup) => {
      if (isMounted) {
        unlisten = cleanup;
      } else {
        cleanup();
      }
    }).catch((err) => setError(String(err)));

    return () => {
      isMounted = false;
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    let isMounted = true;
    let unlisten: (() => void) | null = null;

    void listen<TranscriptionCompleteEvent>(TRANSCRIPTION_COMPLETE_EVENT, (event) => {
      const { meetingId, success, error } = event.payload;

      if (!success) {
        setError(error ? `Transcription failed: ${error}` : 'Transcription failed after recording stopped.');
      }

      if (selectedMeetingIdRef.current === meetingId) {
        loadMeeting(meetingId, { preserveDirtyNotes: true });
      }
      loadMeetings(selectedMeetingIdRef.current ?? undefined);

      setIsTranscribing(false);
    }).then((cleanup) => {
      if (isMounted) {
        unlisten = cleanup;
      } else {
        cleanup();
      }
    }).catch((err) => setError(String(err)));

    return () => {
      isMounted = false;
      unlisten?.();
    };
  }, []);
}
