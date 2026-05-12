import type { InputDeviceInfo, TranscriptionModel, WhisperXDevice, WhisperXSetupProgressEvent, WhisperXStatus } from './tauriApi';

const TRANSCRIPTION_MODELS: { value: TranscriptionModel; label: string }[] = [
  {
    value: 'whisperx',
    label: 'WhisperX Local (structured)',
  },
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
  isSettingUpWhisperX: boolean;
  selectedInputDeviceName: string;
  selectedTranscriptionModel: TranscriptionModel;
  selectedWhisperXDevice: WhisperXDevice;
  transcriptionPrompt: string;
  whisperXSetupLogs: string[];
  whisperXSetupProgress: WhisperXSetupProgressEvent | null;
  whisperXStatus: WhisperXStatus | null;
  onRefreshInputDevices: () => void;
  onRefreshWhisperXStatus: () => void;
  onSelectInputDevice: (deviceName: string) => void;
  onSelectTranscriptionModel: (model: TranscriptionModel) => void;
  onSelectWhisperXDevice: (device: WhisperXDevice) => void;
  onSetupWhisperX: () => void;
  onTranscriptionPromptChange: (prompt: string) => void;
};

type SettingsIconName = 'mic' | 'memory' | 'description' | 'check' | 'terminal';

function SettingsIcon({ name }: { name: SettingsIconName }) {
  return (
    <svg className="settings-section-icon" aria-hidden="true" viewBox="0 0 24 24" fill="none">
      {name === 'mic' ? (
        <>
          <path d="M12 3.75a3.25 3.25 0 0 0-3.25 3.25v4a3.25 3.25 0 0 0 6.5 0v-4A3.25 3.25 0 0 0 12 3.75Z" />
          <path d="M5.75 10.5A6.25 6.25 0 0 0 12 16.75m0 0a6.25 6.25 0 0 0 6.25-6.25M12 16.75v3.5M8.75 20.25h6.5" />
        </>
      ) : null}
      {name === 'memory' ? (
        <>
          <path d="M7 6.25h10A.75.75 0 0 1 17.75 7v10a.75.75 0 0 1-.75.75H7a.75.75 0 0 1-.75-.75V7A.75.75 0 0 1 7 6.25Z" />
          <path d="M9.25 9.25h5.5v5.5h-5.5v-5.5ZM9 2.75v3.5M12 2.75v3.5M15 2.75v3.5M9 17.75v3.5M12 17.75v3.5M15 17.75v3.5M2.75 9h3.5M2.75 12h3.5M2.75 15h3.5M17.75 9h3.5M17.75 12h3.5M17.75 15h3.5" />
        </>
      ) : null}
      {name === 'description' ? (
        <>
          <path d="M7 3.75h6.25L17.75 8.25V20A.75.75 0 0 1 17 20.75H7A.75.75 0 0 1 6.25 20V4.5A.75.75 0 0 1 7 3.75Z" />
          <path d="M13.25 3.75V8.25H17.75M9 12h6M9 15h6M9 18h3" />
        </>
      ) : null}
      {name === 'check' ? (
        <>
          <path d="M20.25 12A8.25 8.25 0 1 1 3.75 12a8.25 8.25 0 0 1 16.5 0Z" />
          <path d="m8.75 12.25 2.25 2.25 4.5-5" />
        </>
      ) : null}
      {name === 'terminal' ? (
        <>
          <path d="M4.75 5.75h14.5A1.25 1.25 0 0 1 20.5 7v10A1.25 1.25 0 0 1 19.25 18.25H4.75A1.25 1.25 0 0 1 3.5 17V7A1.25 1.25 0 0 1 4.75 5.75Z" />
          <path d="m7.25 9.5 2 2-2 2M11.25 14h4.5" />
        </>
      ) : null}
    </svg>
  );
}

function SettingsView({
  inputDevices,
  isRecording,
  isRecordingActionPending,
  isSettingUpWhisperX,
  selectedInputDeviceName,
  selectedTranscriptionModel,
  selectedWhisperXDevice,
  transcriptionPrompt,
  whisperXSetupLogs,
  whisperXSetupProgress,
  whisperXStatus,
  onRefreshInputDevices,
  onRefreshWhisperXStatus,
  onSelectInputDevice,
  onSelectTranscriptionModel,
  onSelectWhisperXDevice,
  onSetupWhisperX,
  onTranscriptionPromptChange,
}: SettingsViewProps) {
  const selectedInputDevice = inputDevices.find((device) => device.name === selectedInputDeviceName);
  const selectedInputConfig = selectedInputDevice?.defaultConfig;

  return (
    <section className="settings-screen" aria-label="Settings">
      <div className="settings-header">
        <h2>Local Settings</h2>
        <p>Configure local audio capture, transcription, and model preferences.</p>
      </div>

      <div className="settings-card">
        <div className="settings-card-heading">
          <SettingsIcon name="mic" />
          <h3>Audio Input</h3>
        </div>

        <label className="device-select-field wide-field">
          <span>Input Device</span>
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

        <div className="settings-info-panel">
          <SettingsIcon name="check" />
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
        </div>

        <p className="settings-hint">
          For best accuracy, use a dedicated mic close to you. Headphone audio is captured from the system output instead of through the microphone when your Linux audio stack exposes a monitor source.
        </p>

        <button className="secondary-action compact-action" onClick={onRefreshInputDevices} type="button">
          Refresh Input Devices
        </button>
      </div>

      <div className="settings-card">
        <div className="settings-card-heading">
          <SettingsIcon name="memory" />
          <h3>Transcription Model</h3>
        </div>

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

        <div className="settings-info-panel">
          <SettingsIcon name="check" />
          <div className="settings-summary">
            <span>Selected model</span>
            <strong>
              {TRANSCRIPTION_MODELS.find((m) => m.value === selectedTranscriptionModel)?.label ?? selectedTranscriptionModel}
            </strong>
          </div>
        </div>

        <label className="device-select-field wide-field">
          <span>WhisperX device</span>
          <select
            onChange={(event) => onSelectWhisperXDevice(event.currentTarget.value as WhisperXDevice)}
            value={selectedWhisperXDevice}
          >
            <option value="cpu">CPU</option>
            <option value="cuda">NVIDIA GPU (CUDA)</option>
          </select>
        </label>

        <p className="settings-hint">
          The GPU option applies to WhisperX only. CUDA uses float16 by default unless WHISPERX_COMPUTE_TYPE is set.
        </p>

        <label className="device-select-field transcription-prompt-field">
          <span>Custom vocabulary and context</span>
          <textarea
            onChange={(event) => onTranscriptionPromptChange(event.currentTarget.value)}
            placeholder="Example: This meeting mentions Acme Cloud, SSO, SOC 2, Terraform, and names like Priya, Mateo, and Nguyen."
            rows={5}
            value={transcriptionPrompt}
          />
        </label>

        <p className="settings-hint">
          These hints are sent with non-diarized OpenAI requests and WhisperX as an initial prompt. WhisperX uses the local command from WHISPERX_COMMAND or your PATH.
        </p>
      </div>

      <div className="settings-card">
        <div className="settings-card-heading">
          <SettingsIcon name="description" />
          <h3>WhisperX Setup</h3>
        </div>

        <div className="settings-info-panel">
          <SettingsIcon name={whisperXStatus?.installed ? 'check' : 'terminal'} />
          <div className="settings-summary">
            <span>WhisperX status</span>
            <strong>{whisperXStatus?.installed ? 'Installed' : 'Not installed'}</strong>
            <span>Active command</span>
            <strong>{whisperXStatus?.activeCommand ?? 'Checking unavailable'}</strong>
            <span>Managed command</span>
            <strong>{whisperXStatus?.managedCommand ?? 'Not resolved'}</strong>
            <span>Details</span>
            <strong>{whisperXStatus?.version ?? whisperXStatus?.error ?? 'No status loaded'}</strong>
          </div>
        </div>

        <div className="recording-actions">
          <button
            className="secondary-action compact-action"
            disabled={isSettingUpWhisperX}
            onClick={onSetupWhisperX}
            type="button"
          >
            {isSettingUpWhisperX ? 'Installing WhisperX...' : 'Install Managed WhisperX'}
          </button>
          <button
            className="secondary-action compact-action"
            disabled={isSettingUpWhisperX}
            onClick={onRefreshWhisperXStatus}
            type="button"
          >
            Refresh WhisperX Status
          </button>
        </div>

        {isSettingUpWhisperX || whisperXSetupProgress ? (
          <div className="whisperx-progress-panel" aria-live="polite">
            <div className="whisperx-progress-header">
              <span>{whisperXSetupProgress?.phase ?? 'setup'}</span>
              <strong>{whisperXSetupProgress?.message ?? 'Preparing setup'}</strong>
            </div>
            {isSettingUpWhisperX && !whisperXSetupProgress?.done ? <div className="indeterminate-progress" /> : null}
            {whisperXSetupLogs.length > 0 ? (
              <div className="whisperx-log" role="log">
                {whisperXSetupLogs.map((line, index) => (
                  <div key={`${index}-${line}`}>{line}</div>
                ))}
              </div>
            ) : null}
            {whisperXSetupProgress?.error ? (
              <p className="settings-hint">Error: {whisperXSetupProgress.error}</p>
            ) : null}
          </div>
        ) : null}
      </div>
    </section>
  );
}

export default SettingsView;
