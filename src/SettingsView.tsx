import type { InputDeviceInfo, TranscriptionModel } from './tauriApi';

const TRANSCRIPTION_MODELS: { value: TranscriptionModel; label: string }[] = [
  {
    value: 'gpt-4o-transcribe',
    label: 'GPT-4o Transcribe (recommended)',
  },
  {
    value: 'gpt-4o-transcribe-diarize',
    label: 'GPT-4o Transcribe + Speaker Labels',
  },
  {
    value: 'whisper-1',
    label: 'Whisper-1 (legacy)',
  },
];

type SettingsViewProps = {
  inputDevices: InputDeviceInfo[];
  isRecording: boolean;
  isRecordingActionPending: boolean;
  selectedInputDeviceName: string;
  selectedTranscriptionModel: TranscriptionModel;
  onRefreshInputDevices: () => void;
  onSelectInputDevice: (deviceName: string) => void;
  onSelectTranscriptionModel: (model: TranscriptionModel) => void;
};

function SettingsView({
  inputDevices,
  isRecording,
  isRecordingActionPending,
  selectedInputDeviceName,
  selectedTranscriptionModel,
  onRefreshInputDevices,
  onSelectInputDevice,
  onSelectTranscriptionModel,
}: SettingsViewProps) {
  const selectedInputDevice = inputDevices.find((device) => device.name === selectedInputDeviceName);
  const selectedInputConfig = selectedInputDevice?.defaultConfig;

  return (
    <section className="settings-screen" aria-label="Settings">
      <div className="settings-header">
        <p className="eyebrow">Settings</p>
        <h2>Audio input</h2>
        <p>Choose the microphone source used for new recordings.</p>
      </div>

      <div className="settings-card">
        <label className="device-select-field wide-field">
          <span>Microphone</span>
          <select
            disabled={isRecording || isRecordingActionPending}
            onChange={(event) => onSelectInputDevice(event.currentTarget.value)}
            value={selectedInputDeviceName}
          >
            {inputDevices.length === 0 ? <option value="">No input devices</option> : null}
            {inputDevices.map((device) => (
              <option key={device.name} value={device.name}>
                {device.name}{device.isDefault ? ' (default)' : ''}
              </option>
            ))}
          </select>
        </label>

        <div className="settings-summary">
          <span>Selected device</span>
          <strong>{selectedInputDevice?.name ?? 'No input selected'}</strong>
          <span>Format</span>
          <strong>
            {selectedInputConfig
              ? `${selectedInputConfig.sampleFormat}, ${selectedInputConfig.channels}ch, ${selectedInputConfig.sampleRate}Hz`
              : selectedInputDevice?.error ?? 'No input config available'}
          </strong>
        </div>

        <button className="secondary-action compact-action" onClick={onRefreshInputDevices} type="button">
          Refresh Input Devices
        </button>
      </div>

      <div className="settings-header">
        <h2>Transcription</h2>
        <p>Choose the model used to convert recordings into text.</p>
      </div>

      <div className="settings-card">
        <label className="device-select-field wide-field">
          <span>Transcription model</span>
          <select
            onChange={(event) => onSelectTranscriptionModel(event.currentTarget.value as TranscriptionModel)}
            value={selectedTranscriptionModel}
          >
            {TRANSCRIPTION_MODELS.map((model) => (
              <option key={model.value} value={model.value}>
                {model.label}
              </option>
            ))}
          </select>
        </label>

        <div className="settings-summary">
          <span>Selected model</span>
          <strong>
            {TRANSCRIPTION_MODELS.find((m) => m.value === selectedTranscriptionModel)?.label ?? selectedTranscriptionModel}
          </strong>
        </div>
      </div>
    </section>
  );
}

export default SettingsView;
