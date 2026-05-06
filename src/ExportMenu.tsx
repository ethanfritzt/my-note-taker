import type { ExportAction } from './exportTypes';

type ExportMenuProps = {
  hasAudio: boolean;
  hasNotes: boolean;
  hasTranscript: boolean;
  isOpen: boolean;
  pendingAction: ExportAction | null;
  onCopyNotes: () => void;
  onDownloadAudio: () => void;
  onDownloadTranscript: () => void;
  onExportNotes: () => void;
  onToggle: () => void;
};

function ExportMenu({
  hasAudio,
  hasNotes,
  hasTranscript,
  isOpen,
  pendingAction,
  onCopyNotes,
  onDownloadAudio,
  onDownloadTranscript,
  onExportNotes,
  onToggle,
}: ExportMenuProps) {
  return (
    <div className="export-menu">
      <button
        aria-expanded={isOpen}
        className="secondary-action compact-action"
        disabled={pendingAction !== null}
        onClick={onToggle}
        type="button"
      >
        {pendingAction ? 'Exporting...' : 'Export'}
      </button>
      {isOpen ? (
        <div className="export-menu-popover">
          <button disabled={!hasNotes} onClick={onCopyNotes} type="button">
            Copy notes to clipboard
          </button>
          <button disabled={!hasNotes} onClick={onExportNotes} type="button">
            Export notes as Markdown
          </button>
          <button disabled={!hasTranscript} onClick={onDownloadTranscript} type="button">
            Download transcript text
          </button>
          <button disabled={!hasAudio} onClick={onDownloadAudio} type="button">
            Download audio file
          </button>
        </div>
      ) : null}
    </div>
  );
}

export default ExportMenu;
