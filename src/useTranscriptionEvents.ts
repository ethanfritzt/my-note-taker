import { useEffect, type Dispatch, type RefObject, type SetStateAction } from 'react';
import { listen } from '@tauri-apps/api/event';
import { TRANSCRIPTION_COMPLETE_EVENT, TRANSCRIPTION_STARTED_EVENT } from './events';
import type { TranscriptionCompleteEvent, TranscriptionStartedEvent } from './tauriApi';

type UseTranscriptionEventsOptions = {
  selectedMeetingIdRef: RefObject<string | null>;
  loadMeeting: (meetingId: string, options?: { activateView?: boolean; preserveDirtyNotes?: boolean }) => void;
  loadMeetings: (nextSelectedId?: string) => void;
  setError: (error: string | null) => void;
  setTranscribingMeetingIds: Dispatch<SetStateAction<string[]>>;
};

function addTranscribingMeetingId(meetingIds: string[], meetingId: string) {
  return meetingIds.includes(meetingId) ? meetingIds : [...meetingIds, meetingId];
}

function removeTranscribingMeetingId(meetingIds: string[], meetingId: string) {
  return meetingIds.filter((id) => id !== meetingId);
}

export function useTranscriptionEvents({
  selectedMeetingIdRef,
  loadMeeting,
  loadMeetings,
  setError,
  setTranscribingMeetingIds,
}: UseTranscriptionEventsOptions) {
  useEffect(() => {
    let isMounted = true;
    let unlisten: (() => void) | null = null;

    void listen<TranscriptionStartedEvent>(TRANSCRIPTION_STARTED_EVENT, (event) => {
      setTranscribingMeetingIds((meetingIds) => addTranscribingMeetingId(meetingIds, event.payload.meetingId));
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
        loadMeeting(meetingId, { activateView: false, preserveDirtyNotes: true });
      }
      loadMeetings();

      setTranscribingMeetingIds((meetingIds) => removeTranscribingMeetingId(meetingIds, meetingId));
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
