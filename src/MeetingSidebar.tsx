import { formatDate } from './formatters';
import type { ActiveView } from './viewTypes';
import type { MeetingSummary } from './tauriApi';

type MeetingSidebarProps = {
  activeView: ActiveView;
  isLoading: boolean;
  meetings: MeetingSummary[];
  selectedMeetingId: string | null;
  onCreateMeeting: () => void;
  onSelectMeeting: (meetingId: string) => void;
  onSelectSettings: () => void;
};

function MeetingSidebar({
  activeView,
  isLoading,
  meetings,
  selectedMeetingId,
  onCreateMeeting,
  onSelectMeeting,
  onSelectSettings,
}: MeetingSidebarProps) {
  return (
    <aside className="sidebar" aria-label="Meetings">
      <button className="new-meeting-button" onClick={onCreateMeeting} type="button">
        New Meeting
      </button>

      <button
        className={activeView === 'settings' ? 'settings-button selected' : 'settings-button'}
        onClick={onSelectSettings}
        type="button"
      >
        Settings
      </button>

      <section className="meeting-list" aria-label="Meeting history">
        {isLoading ? <p className="sidebar-note">Loading meetings...</p> : null}
        {!isLoading && meetings.length === 0 ? (
          <p className="sidebar-note">No meetings yet. Create one to start.</p>
        ) : null}
        {meetings.map((meeting) => (
          <button
            className={meeting.id === selectedMeetingId ? 'meeting-card selected' : 'meeting-card'}
            key={meeting.id}
            onClick={() => onSelectMeeting(meeting.id)}
            type="button"
          >
            <span>{meeting.title}</span>
            <small>{formatDate(meeting.createdAt)}</small>
          </button>
        ))}
      </section>
    </aside>
  );
}

export default MeetingSidebar;
