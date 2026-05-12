import { useState } from 'react';
import type { InputDeviceInfo } from './tauriApi';

type DashboardViewProps = {
  inputDevices: InputDeviceInfo[];
  isCreatingMeeting: boolean;
  selectedInputDeviceName: string;
  onCreateMeeting: (title: string) => void;
  onSelectInputDevice: (deviceName: string) => void;
};

function DashboardView({
  inputDevices,
  isCreatingMeeting,
  selectedInputDeviceName,
  onCreateMeeting,
  onSelectInputDevice,
}: DashboardViewProps) {
  const [title, setTitle] = useState('Untitled meeting');
  const selectedInputDevice = inputDevices.find((device) => device.name === selectedInputDeviceName);

  function submitDashboardMeeting(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();

    const cleanTitle = title.trim();

    if (!cleanTitle) {
      return;
    }

    onCreateMeeting(cleanTitle);
  }

  return (
    <section className="dashboard-screen" aria-label="Dashboard">
      <div className="dashboard-hero">
        <h1>Ready to capture your session?</h1>
        <p>Local-first recording with transcript and notes stored on this machine.</p>
      </div>

      <form className="dashboard-card" onSubmit={submitDashboardMeeting}>
        <label className="dashboard-title-field">
          <span>Session Title</span>
          <input
            onChange={(event) => setTitle(event.currentTarget.value)}
            placeholder="Untitled Meeting"
            type="text"
            value={title}
          />
        </label>

        <section className="dashboard-widget" aria-label="Input source">
          <div className="dashboard-widget-heading">
            <span>Input Source</span>
            <strong>{selectedInputDevice?.error ? 'Issue' : 'Active'}</strong>
          </div>
          <div className="dashboard-device-row">
            <div className="dashboard-device-mark" aria-hidden="true">M</div>
            <div>
              <strong>{selectedInputDevice?.name ?? 'System default microphone'}</strong>
              <span>{selectedInputDevice?.isDefault ? 'Default input' : 'Selected input'}</span>
            </div>
          </div>

          <label className="dashboard-input-select">
            <span>Choose microphone</span>
            <select
              disabled={inputDevices.length === 0 || isCreatingMeeting}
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
        </section>

        <button className="primary-action dashboard-start-button" disabled={isCreatingMeeting || !title.trim()} type="submit">
          {isCreatingMeeting ? 'Creating...' : 'Start New Meeting'}
        </button>
      </form>
    </section>
  );
}

export default DashboardView;
