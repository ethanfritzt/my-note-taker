import { formatDuration } from './formatters';

type RecordingControlsProps = {
  canGenerateNotes: boolean;
  canRecord: boolean;
  canTranscribe: boolean;
  durationSeconds: number | null;
  isGeneratingNotes: boolean;
  isRecording: boolean;
  isRecordingActionPending: boolean;
  isTranscribing: boolean;
  selectedInputDeviceName: string | null;
  onGenerateNotes: () => void;
  onStartRecording: () => void;
  onStopRecording: () => void;
  onTranscribeMeeting: () => void;
};

function RecordingControls({
  canGenerateNotes,
  canRecord,
  canTranscribe,
  durationSeconds,
  isGeneratingNotes,
  isRecording,
  isRecordingActionPending,
  isTranscribing,
  selectedInputDeviceName,
  onGenerateNotes,
  onStartRecording,
  onStopRecording,
  onTranscribeMeeting,
}: RecordingControlsProps) {
  return (
    <div className="controls-panel">
      <div>
        <p className="panel-label">Mic recording</p>
        <strong>{formatDuration(durationSeconds)}</strong>
        <p className="device-hint">
          Input: {selectedInputDeviceName ?? 'No input selected'}
        </p>
      </div>
      <div className="control-actions">
        <button
          className="primary-action"
          disabled={!canRecord || isRecording || isRecordingActionPending}
          onClick={onStartRecording}
          type="button"
        >
          {isRecordingActionPending && !isRecording ? 'Starting...' : 'Record'}
        </button>
        <button
          className="secondary-action"
          disabled={!isRecording || isRecordingActionPending}
          onClick={onStopRecording}
          type="button"
        >
          {isRecordingActionPending && isRecording ? 'Finalizing...' : 'Stop'}
        </button>
        <button
          className="secondary-action"
          disabled={!canTranscribe || isTranscribing}
          onClick={onTranscribeMeeting}
          type="button"
        >
          {isTranscribing && !isRecording ? 'Transcribing...' : 'Re-transcribe'}
        </button>
        <button
          className="secondary-action"
          disabled={!canGenerateNotes}
          onClick={onGenerateNotes}
          type="button"
        >
          {isGeneratingNotes ? 'Generating...' : 'Generate Notes'}
        </button>
      </div>
    </div>
  );
}

export default RecordingControls;
