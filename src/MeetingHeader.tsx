import ExportMenu from './ExportMenu';
import { formatDate } from './formatters';
import type { ExportAction } from './exportTypes';
import type { MeetingDetail, MeetingStatus } from './tauriApi';

const statusLabels: Record<MeetingStatus, string> = {
  draft: 'Draft',
  ready: 'Ready',
  recording: 'Recording',
  recorded: 'Recorded',
  transcribed: 'Transcribed',
  complete: 'Complete',
};

type MeetingHeaderProps = {
  hasNotes: boolean;
  isDeletingMeeting: boolean;
  isEditingTitle: boolean;
  isExportMenuOpen: boolean;
  isRecording: boolean;
  isSavingTitle: boolean;
  meeting: MeetingDetail;
  pendingExportAction: ExportAction | null;
  titleDraft: string;
  onCancelEditingTitle: () => void;
  onCopyNotes: () => void;
  onDeleteMeeting: () => void;
  onDownloadAudio: () => void;
  onDownloadTranscript: () => void;
  onExportNotes: () => void;
  onSaveTitle: (event: React.FormEvent<HTMLFormElement>) => void;
  onStartEditingTitle: () => void;
  onTitleDraftChange: (title: string) => void;
  onToggleExportMenu: () => void;
};

function MeetingHeader({
  hasNotes,
  isDeletingMeeting,
  isEditingTitle,
  isExportMenuOpen,
  isRecording,
  isSavingTitle,
  meeting,
  pendingExportAction,
  titleDraft,
  onCancelEditingTitle,
  onCopyNotes,
  onDeleteMeeting,
  onDownloadAudio,
  onDownloadTranscript,
  onExportNotes,
  onSaveTitle,
  onStartEditingTitle,
  onTitleDraftChange,
  onToggleExportMenu,
}: MeetingHeaderProps) {
  return (
    <div className="detail-header">
      <div className="detail-title-block">
        <div className="live-indicator" aria-hidden="true" />
        {isEditingTitle ? (
          <form className="title-edit-form" onSubmit={onSaveTitle}>
            <input
              aria-label="Meeting title"
              autoFocus
              disabled={isSavingTitle}
              onChange={(event) => onTitleDraftChange(event.currentTarget.value)}
              type="text"
              value={titleDraft}
            />
            <div className="title-edit-actions">
              <button className="primary-action compact-action" disabled={isSavingTitle || !titleDraft.trim()} type="submit">
                {isSavingTitle ? 'Saving...' : 'Save'}
              </button>
              <button className="secondary-action compact-action" disabled={isSavingTitle} onClick={onCancelEditingTitle} type="button">
                Cancel
              </button>
            </div>
          </form>
        ) : (
          <div className="title-display">
            <h2>{meeting.title}</h2>
            <button className="secondary-action compact-action" onClick={onStartEditingTitle} type="button">
              Edit
            </button>
          </div>
        )}
        <span className="meeting-date">{formatDate(meeting.createdAt)}</span>
      </div>
      <div className="session-actions" aria-label="Session actions">
        <span className={`status-pill ${meeting.status}`}>
          {statusLabels[meeting.status] ?? meeting.status}
        </span>
        <ExportMenu
          hasAudio={Boolean(meeting.audioPath)}
          hasNotes={hasNotes}
          hasTranscript={Boolean(meeting.transcript)}
          isOpen={isExportMenuOpen}
          onCopyNotes={onCopyNotes}
          onDownloadAudio={onDownloadAudio}
          onDownloadTranscript={onDownloadTranscript}
          onExportNotes={onExportNotes}
          onToggle={onToggleExportMenu}
          pendingAction={pendingExportAction}
        />
        <button
          className="danger-action compact-action"
          disabled={isRecording || isDeletingMeeting}
          onClick={onDeleteMeeting}
          type="button"
        >
          {isDeletingMeeting ? 'Deleting...' : 'Delete session'}
        </button>
      </div>
    </div>
  );
}

export default MeetingHeader;
