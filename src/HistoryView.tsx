import { useDeferredValue, useState } from 'react';
import { formatDate, formatDuration } from './formatters';
import type { MeetingStatus, MeetingSummary } from './tauriApi';

const statusLabels: Record<MeetingStatus, string> = {
  draft: 'Draft',
  ready: 'Ready',
  recording: 'Recording',
  recorded: 'Recorded',
  transcribed: 'Transcribed',
  complete: 'Complete',
};

type HistoryFilter = 'all' | 'this-week' | 'transcribed' | 'complete';

type HistoryViewProps = {
  isLoading: boolean;
  meetings: MeetingSummary[];
  onCreateMeeting: () => void;
  onOpenMeeting: (meetingId: string) => void;
};

function HistoryView({ isLoading, meetings, onCreateMeeting, onOpenMeeting }: HistoryViewProps) {
  const [searchQuery, setSearchQuery] = useState('');
  const [activeFilter, setActiveFilter] = useState<HistoryFilter>('all');
  const deferredSearchQuery = useDeferredValue(searchQuery);
  const cleanSearch = deferredSearchQuery.trim().toLocaleLowerCase();
  const filteredMeetings = meetings.filter((meeting) => {
    if (!matchesFilter(meeting, activeFilter)) {
      return false;
    }

    if (!cleanSearch) {
      return true;
    }

    return [meeting.title, statusLabels[meeting.status], formatDate(meeting.createdAt), formatDuration(meeting.durationSeconds)]
      .some((value) => value.toLocaleLowerCase().includes(cleanSearch));
  });

  return (
    <section className="history-screen" aria-label="Meeting history">
      <div className="history-topbar">
        <div>
          <h2>History</h2>
        </div>
        <button className="primary-action compact-action" onClick={onCreateMeeting} type="button">
          New Meeting
        </button>
      </div>

      <div className="page-header">
        <div>
          <h1>Meeting History</h1>
          <p>Review and manage your locally stored sessions.</p>
        </div>
        <label className="history-search">
          <span className="sr-only">Search meetings</span>
          <input
            onChange={(event) => setSearchQuery(event.currentTarget.value)}
            placeholder="Search meetings..."
            type="search"
            value={searchQuery}
          />
        </label>
      </div>

      <div className="filter-chips" aria-label="Meeting filters">
        <FilterChip
          count={meetings.length}
          isActive={activeFilter === 'all'}
          label="All Sessions"
          onClick={() => setActiveFilter('all')}
        />
        <FilterChip
          count={meetings.filter(isThisWeek).length}
          isActive={activeFilter === 'this-week'}
          label="This Week"
          onClick={() => setActiveFilter('this-week')}
        />
        <FilterChip
          count={meetings.filter((meeting) => meeting.status === 'transcribed').length}
          isActive={activeFilter === 'transcribed'}
          label="Transcribed"
          onClick={() => setActiveFilter('transcribed')}
        />
        <FilterChip
          count={meetings.filter((meeting) => meeting.status === 'complete').length}
          isActive={activeFilter === 'complete'}
          label="Complete"
          onClick={() => setActiveFilter('complete')}
        />
      </div>

      <div className="history-table-card">
        {isLoading ? (
          <p className="history-empty">Loading meetings...</p>
        ) : filteredMeetings.length === 0 ? (
          <p className="history-empty">No meetings match this view.</p>
        ) : (
          <div className="history-table-scroll">
            <table className="history-table">
              <thead>
                <tr>
                  <th>Title</th>
                  <th>Date</th>
                  <th>Status</th>
                  <th>Duration</th>
                  <th className="history-actions-heading">Actions</th>
                </tr>
              </thead>
              <tbody>
                {filteredMeetings.map((meeting) => (
                  <tr key={meeting.id}>
                    <td>
                      <div className="history-title-cell">
                        <span className="history-row-icon" aria-hidden="true">M</span>
                        <div>
                          <strong>{meeting.title}</strong>
                          <span>Stored locally</span>
                        </div>
                      </div>
                    </td>
                    <td className="history-mono">{formatDate(meeting.createdAt)}</td>
                    <td>
                      <span className={`status-pill ${meeting.status}`}>
                        {statusLabels[meeting.status] ?? meeting.status}
                      </span>
                    </td>
                    <td className="history-mono">{formatDuration(meeting.durationSeconds)}</td>
                    <td className="history-actions-cell">
                      <button className="secondary-action compact-action" onClick={() => onOpenMeeting(meeting.id)} type="button">
                        View
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
        <div className="history-table-footer">
          <span>
            Showing {filteredMeetings.length} of {meetings.length}
          </span>
        </div>
      </div>
    </section>
  );
}

type FilterChipProps = {
  count: number;
  isActive: boolean;
  label: string;
  onClick: () => void;
};

function FilterChip({ count, isActive, label, onClick }: FilterChipProps) {
  return (
    <button className={isActive ? 'filter-chip selected' : 'filter-chip'} onClick={onClick} type="button">
      {label}
      <span>{count}</span>
    </button>
  );
}

function matchesFilter(meeting: MeetingSummary, filter: HistoryFilter) {
  if (filter === 'this-week') {
    return isThisWeek(meeting);
  }

  if (filter === 'transcribed') {
    return meeting.status === 'transcribed';
  }

  if (filter === 'complete') {
    return meeting.status === 'complete';
  }

  return true;
}

function isThisWeek(meeting: MeetingSummary) {
  const createdAt = new Date(meeting.createdAt);

  if (Number.isNaN(createdAt.getTime())) {
    return false;
  }

  const now = new Date();
  const startOfWeek = new Date(now);
  startOfWeek.setHours(0, 0, 0, 0);
  startOfWeek.setDate(now.getDate() - now.getDay());

  return createdAt >= startOfWeek;
}

export default HistoryView;
