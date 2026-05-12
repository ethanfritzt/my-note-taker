import type { ActiveView } from './viewTypes';

type SidebarIconName = 'meetings' | 'history' | 'settings' | 'record';

type MeetingSidebarProps = {
  activeView: ActiveView;
  onCreateMeeting: () => void;
  onSelectDashboard: () => void;
  onSelectHistory: () => void;
  onSelectSettings: () => void;
};

function SidebarIcon({ name }: { name: SidebarIconName }) {
  return (
    <svg className="sidebar-icon" aria-hidden="true" viewBox="0 0 24 24" fill="none">
      {name === 'meetings' ? (
        <>
          <path d="M6 5.75h12A2.25 2.25 0 0 1 20.25 8v8A2.25 2.25 0 0 1 18 18.25H6A2.25 2.25 0 0 1 3.75 16V8A2.25 2.25 0 0 1 6 5.75Z" />
          <path d="M8 9h8M8 12h5M8 15h3" />
        </>
      ) : null}
      {name === 'history' ? (
        <>
          <path d="M4.75 12A7.25 7.25 0 1 0 7 6.74" />
          <path d="M4.75 5.25v4h4" />
          <path d="M12 8.25V12l2.5 2" />
        </>
      ) : null}
      {name === 'settings' ? (
        <>
          <path d="M12 8.75a3.25 3.25 0 1 1 0 6.5 3.25 3.25 0 0 1 0-6.5Z" />
          <path d="M19.25 13.4v-2.8l-2.02-.52a5.8 5.8 0 0 0-.68-1.63l1.06-1.8-1.98-1.98-1.8 1.06a5.8 5.8 0 0 0-1.63-.68L11.68 2.5h-2.8l-.52 2.05a5.8 5.8 0 0 0-1.63.68l-1.8-1.06-1.98 1.98 1.06 1.8a5.8 5.8 0 0 0-.68 1.63l-2.02.52v2.8l2.02.52c.16.58.39 1.13.68 1.63l-1.06 1.8 1.98 1.98 1.8-1.06c.5.29 1.05.52 1.63.68l.52 2.05h2.8l.52-2.05c.58-.16 1.13-.39 1.63-.68l1.8 1.06 1.98-1.98-1.06-1.8c.29-.5.52-1.05.68-1.63l2.02-.52Z" />
        </>
      ) : null}
      {name === 'record' ? (
        <>
          <path d="M12 5.75v12.5" />
          <path d="M5.75 12h12.5" />
        </>
      ) : null}
    </svg>
  );
}

function MeetingSidebar({
  activeView,
  onCreateMeeting,
  onSelectDashboard,
  onSelectHistory,
  onSelectSettings,
}: MeetingSidebarProps) {
  return (
    <aside className="sidebar" aria-label="Primary navigation">
      <button className="new-meeting-button" onClick={onCreateMeeting} type="button">
        <SidebarIcon name="record" />
        New Meeting
      </button>

      <nav className="sidebar-nav" aria-label="Primary navigation">
        <button
          className={activeView === 'dashboard' || activeView === 'meeting' ? 'nav-button selected' : 'nav-button'}
          onClick={onSelectDashboard}
          type="button"
        >
          <SidebarIcon name="meetings" />
          Meetings
        </button>
        <button
          className={activeView === 'history' ? 'nav-button selected' : 'nav-button'}
          onClick={onSelectHistory}
          type="button"
        >
          <SidebarIcon name="history" />
          History
        </button>
        <button
          className={activeView === 'settings' ? 'settings-button selected' : 'settings-button'}
          onClick={onSelectSettings}
          type="button"
        >
          <SidebarIcon name="settings" />
          Settings
        </button>
      </nav>
    </aside>
  );
}

export default MeetingSidebar;
