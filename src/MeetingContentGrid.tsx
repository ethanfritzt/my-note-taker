import {
  Children,
  cloneElement,
  isValidElement,
  useDeferredValue,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent,
  type PointerEvent,
  type ReactElement,
  type ReactNode,
} from 'react';
import ReactMarkdown from 'react-markdown';
import remarkGfm from 'remark-gfm';
import { formatTranscriptDisplay, parseSpeakerTranscript, type TranscriptMessage } from './formatters';
import type { TranscriptSegmentDetail } from './tauriApi';

type MeetingContentGridProps = {
  isGeneratingNotes: boolean;
  isSavingNotes: boolean;
  isRecording: boolean;
  isTranscribing: boolean;
  notesDraft: string;
  transcript: string | null;
  transcriptSegments: TranscriptSegmentDetail[];
  onNotesChange: (notes: string) => void;
  onSaveNotes: () => void;
};

const DEFAULT_NOTES_PANEL_WIDTH = 640;
const MIN_NOTES_PANEL_WIDTH = 420;
const MIN_TRANSCRIPT_WIDTH = 560;

function MeetingContentGrid({
  isGeneratingNotes,
  isSavingNotes,
  isRecording,
  isTranscribing,
  notesDraft,
  transcript,
  transcriptSegments,
  onNotesChange,
  onSaveNotes,
}: MeetingContentGridProps) {
  const [transcriptSearch, setTranscriptSearch] = useState('');
  const [notesView, setNotesView] = useState<'edit' | 'preview'>('edit');
  const [notesPanelWidth, setNotesPanelWidth] = useState(DEFAULT_NOTES_PANEL_WIDTH);
  const [isResizingNotes, setIsResizingNotes] = useState(false);
  const contentGridRef = useRef<HTMLDivElement>(null);
  const resizeStartRef = useRef({ pointerX: 0, width: DEFAULT_NOTES_PANEL_WIDTH });
  const deferredTranscriptSearch = useDeferredValue(transcriptSearch);
  const cleanSearch = deferredTranscriptSearch.trim();
  const structuredMessages = mergeTranscriptMessages(transcriptSegments.map(segmentToMessage));
  const speakerMessages = structuredMessages.length > 0 ? structuredMessages : parseSpeakerTranscript(transcript);
  const hasTranscript = Boolean(transcript?.trim());
  const filteredMessages = cleanSearch
    ? speakerMessages.filter((message) => messageMatchesSearch(message, cleanSearch))
    : speakerMessages;
  const transcriptMatchCount = countTranscriptMatches(transcript, cleanSearch);
  const rawTranscriptHasSearchMatch = Boolean(transcript && matchesSearch(transcript, cleanSearch));
  const contentGridStyle = {
    '--notes-panel-width': `${notesPanelWidth}px`,
  } as CSSProperties;

  function getConstrainedNotesPanelWidth(width: number) {
    const gridWidth = contentGridRef.current?.clientWidth ?? window.innerWidth;
    const maxWidth = Math.max(MIN_NOTES_PANEL_WIDTH, gridWidth - MIN_TRANSCRIPT_WIDTH);

    return Math.min(Math.max(width, MIN_NOTES_PANEL_WIDTH), maxWidth);
  }

  function startResizingNotes(event: PointerEvent<HTMLButtonElement>) {
    event.currentTarget.setPointerCapture(event.pointerId);
    resizeStartRef.current = { pointerX: event.clientX, width: notesPanelWidth };
    setIsResizingNotes(true);
  }

  function resizeNotes(event: PointerEvent<HTMLButtonElement>) {
    if (!isResizingNotes) {
      return;
    }

    const pointerDelta = resizeStartRef.current.pointerX - event.clientX;
    setNotesPanelWidth(getConstrainedNotesPanelWidth(resizeStartRef.current.width + pointerDelta));
  }

  function stopResizingNotes(event: PointerEvent<HTMLButtonElement>) {
    if (!isResizingNotes) {
      return;
    }

    event.currentTarget.releasePointerCapture(event.pointerId);
    setIsResizingNotes(false);
  }

  function resizeNotesWithKeyboard(event: KeyboardEvent<HTMLButtonElement>) {
    const resizeAmount = event.shiftKey ? 80 : 24;

    if (event.key === 'ArrowLeft') {
      event.preventDefault();
      setNotesPanelWidth((width) => getConstrainedNotesPanelWidth(width + resizeAmount));
    }

    if (event.key === 'ArrowRight') {
      event.preventDefault();
      setNotesPanelWidth((width) => getConstrainedNotesPanelWidth(width - resizeAmount));
    }
  }

  function renderTranscript() {
    if (isTranscribing && !isRecording) {
      return <p className="transcript-status">Transcribing recording...</p>;
    }

    if (speakerMessages.length > 0) {
      if (filteredMessages.length === 0) {
        return <p className="transcript-status">No transcript matches found.</p>;
      }

      return <TranscriptThread messages={filteredMessages} searchQuery={cleanSearch} />;
    }

    if (cleanSearch && hasTranscript && !rawTranscriptHasSearchMatch) {
      return <p className="transcript-status">No transcript matches found.</p>;
    }

    if (cleanSearch && transcript?.trim()) {
      return (
        <p className="transcript-status">
          <HighlightedText query={cleanSearch} text={transcript.trim()} />
        </p>
      );
    }

    return <p className="transcript-status">{formatTranscriptDisplay(transcript, isRecording)}</p>;
  }

  function renderSearchStatus() {
    if (!cleanSearch) {
      return null;
    }

    if (transcriptMatchCount === 0) {
      return <span className="transcript-search-count">No matches</span>;
    }

    return (
      <span className="transcript-search-count">
        {transcriptMatchCount} {transcriptMatchCount === 1 ? 'match' : 'matches'}
      </span>
    );
  }

  return (
    <div
      className={isResizingNotes ? 'content-grid resizing-notes' : 'content-grid'}
      ref={contentGridRef}
      style={contentGridStyle}
    >
      <section className="transcript-canvas" aria-label="Meeting transcript">
        <div className="transcript-toolbar">
          <div className="card-heading">
            <p className="eyebrow">Transcript</p>
            <h3>Live Transcript</h3>
          </div>
        {hasTranscript ? (
          <div className="transcript-search" role="search">
            <label className="sr-only" htmlFor="transcript-search">
              Search transcript
            </label>
            <input
              id="transcript-search"
              onChange={(event) => setTranscriptSearch(event.currentTarget.value)}
              placeholder="Search transcript..."
              type="search"
              value={transcriptSearch}
            />
            {renderSearchStatus()}
            {transcriptSearch ? (
              <button className="transcript-search-clear" onClick={() => setTranscriptSearch('')} type="button">
                Clear
              </button>
            ) : null}
          </div>
        ) : null}
        </div>
        <div className="transcript-scroll">
          {renderTranscript()}
        </div>
      </section>

      <button
        aria-label="Resize meeting notes panel"
        aria-valuemax={900}
        aria-valuemin={MIN_NOTES_PANEL_WIDTH}
        aria-valuenow={notesPanelWidth}
        className="notes-resize-handle"
        onKeyDown={resizeNotesWithKeyboard}
        onPointerCancel={stopResizingNotes}
        onPointerDown={startResizingNotes}
        onPointerMove={resizeNotes}
        onPointerUp={stopResizingNotes}
        type="button"
      />

      <aside className="notes-sidebar" aria-label="Meeting notes">
        <div className="notes-sidebar-heading split-heading">
          <div>
            <p className="eyebrow">Meeting notes</p>
            <h3>Notes</h3>
          </div>
          <div className="notes-actions">
            <div className="notes-view-toggle" aria-label="Notes view">
              <button
                aria-pressed={notesView === 'edit'}
                className={notesView === 'edit' ? 'active' : ''}
                onClick={() => setNotesView('edit')}
                type="button"
              >
                Edit
              </button>
              <button
                aria-pressed={notesView === 'preview'}
                className={notesView === 'preview' ? 'active' : ''}
                onClick={() => setNotesView('preview')}
                type="button"
              >
                Preview
              </button>
            </div>
            <button
              className="secondary-action compact-action"
              disabled={isSavingNotes || isGeneratingNotes}
              onClick={onSaveNotes}
              type="button"
            >
              {isSavingNotes ? 'Saving...' : 'Save notes'}
            </button>
          </div>
        </div>
        <div className="notes-sidebar-body">
          <section className="notes-summary-card">
            <div className="notes-card-title">
              <span aria-hidden="true">*</span>
              <h4>Live Summary</h4>
            </div>
            <p>{notesDraft.trim() ? 'Generated meeting notes are ready to review, edit, and save.' : 'Generate notes after transcription to create a structured summary here.'}</p>
          </section>

          <section className="notes-editor-panel">
            <div className="notes-card-title muted-title">
              <span aria-hidden="true">#</span>
              <h4>Scratchpad</h4>
            </div>
            {notesView === 'preview' ? (
              <MarkdownPreview
                markdown={notesDraft}
                isGeneratingNotes={isGeneratingNotes}
                onMarkdownChange={onNotesChange}
              />
            ) : (
              <textarea
                aria-label="Meeting notes"
                disabled={isGeneratingNotes}
                onChange={(event) => onNotesChange(event.currentTarget.value)}
                placeholder="Type personal notes here in markdown..."
                value={isGeneratingNotes ? 'Generating structured notes with OpenAI...' : notesDraft}
              />
            )}
          </section>
        </div>
      </aside>
    </div>
  );
}

type MarkdownPreviewProps = {
  isGeneratingNotes: boolean;
  markdown: string;
  onMarkdownChange: (markdown: string) => void;
};

function MarkdownPreview({ isGeneratingNotes, markdown, onMarkdownChange }: MarkdownPreviewProps) {
  if (isGeneratingNotes) {
    return <p className="notes-preview notes-preview-empty">Generating structured notes with OpenAI...</p>;
  }

  if (!markdown.trim()) {
    return <p className="notes-preview notes-preview-empty">Generated notes will appear here.</p>;
  }

  return (
    <div className="notes-preview">
      <ReactMarkdown
        components={{
          li({ children, className, node, ...props }) {
            const isTaskListItem = className?.split(' ').includes('task-list-item');
            const lineNumber = node?.position?.start.line;

            if (!isTaskListItem || lineNumber === undefined) {
              return (
                <li className={className} {...props}>
                  {children}
                </li>
              );
            }

            return (
              <li className={className} {...props}>
                {replaceTaskCheckbox(children, markdown, lineNumber, onMarkdownChange)}
              </li>
            );
          },
          input({ checked, type, ...props }) {
            return (
              <input
                {...props}
                checked={Boolean(checked)}
                type={type}
              />
            );
          },
        }}
        remarkPlugins={[remarkGfm]}
        skipHtml
      >
        {markdown}
      </ReactMarkdown>
    </div>
  );
}

function replaceTaskCheckbox(
  children: ReactNode,
  markdown: string,
  lineNumber: number,
  onMarkdownChange: (markdown: string) => void,
): ReactNode {
  return Children.map(children, (child) => {
    if (!isValidElement(child)) {
      return child;
    }

    const childProps = child.props as { children?: ReactNode; type?: string };

    if (child.type === 'input' && childProps.type === 'checkbox') {
      return (
        <input
          checked={getMarkdownTaskChecked(markdown, lineNumber)}
          type="checkbox"
          onChange={(event) => {
            onMarkdownChange(toggleMarkdownTaskLine(markdown, lineNumber, event.currentTarget.checked));
          }}
        />
      );
    }

    if (childProps.children === undefined) {
      return child;
    }

    return cloneElement(child as ReactElement<{ children?: ReactNode }>, {
      children: replaceTaskCheckbox(childProps.children, markdown, lineNumber, onMarkdownChange),
    });
  });
}

function getMarkdownTaskChecked(markdown: string, lineNumber: number) {
  const line = markdown.replace(/\r\n/g, '\n').split('\n')[lineNumber - 1];
  const taskMatch = line?.match(/^\s*[-*+]\s+\[([ xX])]\s+/);

  return taskMatch?.[1].toLocaleLowerCase() === 'x';
}

function toggleMarkdownTaskLine(markdown: string, lineNumber: number, checked: boolean) {
  const lines = markdown.replace(/\r\n/g, '\n').split('\n');
  const lineIndex = lineNumber - 1;
  const line = lines[lineIndex];

  if (line === undefined) {
    return markdown;
  }

  const taskMatch = line.match(/^(\s*[-*+]\s+\[)([ xX])(]\s+.*)$/);

  if (!taskMatch) {
    return markdown;
  }

  lines[lineIndex] = `${taskMatch[1]}${checked ? 'x' : ' '}${taskMatch[3]}`;

  return lines.join('\n');
}

type TranscriptThreadProps = {
  messages: TranscriptMessage[];
  searchQuery: string;
};

function TranscriptThread({ messages, searchQuery }: TranscriptThreadProps) {
  const speakers = Array.from(new Set(messages.map((message) => message.speaker).filter((speaker) => speaker !== null)));

  return (
    <div className="transcript-thread" aria-label="Speaker-aware transcript">
      {messages.map((message, index) => {
        const speaker = message.speaker;
        const hasSpeaker = speaker !== null;
        const speakerIndex = hasSpeaker ? speakers.indexOf(speaker) % 6 : 0;
        const speakerInitial = hasSpeaker ? speaker.trim().charAt(0).toUpperCase() || '?' : 'T';

        return (
          <section
            className={`transcript-message ${hasSpeaker ? `speaker-theme-${speakerIndex}` : 'transcript-message-no-speaker'}`}
            key={`${message.timestamp}-${index}`}
          >
            <div className="transcript-time-rail">
              <time>
                <HighlightedText query={searchQuery} text={message.timestamp} />
              </time>
            </div>
            <div className="message-content">
              <div className="message-meta">
                {hasSpeaker ? (
                  <span className="speaker-name">
                    <HighlightedText query={searchQuery} text={speaker} />
                  </span>
                ) : (
                  <span className="speaker-name">Speaker {speakerInitial}</span>
                )}
              </div>
              <p className="message-text">
                <HighlightedText query={searchQuery} text={message.text} />
              </p>
            </div>
          </section>
        );
      })}
    </div>
  );
}

type HighlightedTextProps = {
  text: string;
  query: string;
};

function HighlightedText({ text, query }: HighlightedTextProps) {
  if (!query.trim()) {
    return text;
  }

  const queryPattern = new RegExp(`(${escapeRegExp(query)})`, 'gi');
  const parts = text.split(queryPattern);

  return parts.map((part, index): ReactNode => {
    if (part.toLocaleLowerCase().localeCompare(query.toLocaleLowerCase()) === 0) {
      return (
        <mark className="transcript-highlight" key={`${part}-${index}`}>
          {part}
        </mark>
      );
    }

    return part;
  });
}

function messageMatchesSearch(message: TranscriptMessage, query: string) {
  return [message.timestamp, message.speaker, message.text].some((value) => value !== null && matchesSearch(value, query));
}

function matchesSearch(value: string, query: string) {
  return value.toLocaleLowerCase().includes(query.toLocaleLowerCase());
}

function countTranscriptMatches(transcript: string | null, query: string) {
  if (!transcript || !query) {
    return 0;
  }

  return transcript.match(new RegExp(escapeRegExp(query), 'gi'))?.length ?? 0;
}

function segmentToMessage(segment: TranscriptSegmentDetail): TranscriptMessage {
  return {
    timestamp: formatTimestamp(segment.startSeconds),
    speaker: segment.speaker,
    text: segment.text,
  };
}

function mergeTranscriptMessages(messages: TranscriptMessage[]) {
  const merged: TranscriptMessage[] = [];

  for (const message of messages) {
    const previous = merged[merged.length - 1];

    if (previous && previous.speaker !== null && previous.speaker === message.speaker) {
      previous.text = `${previous.text} ${message.text}`.trim();
      continue;
    }

    merged.push({ ...message });
  }

  return merged;
}

function formatTimestamp(seconds: number) {
  const totalSeconds = Math.max(0, Math.floor(seconds));
  const hours = Math.floor(totalSeconds / 3600);
  const minutes = Math.floor((totalSeconds % 3600) / 60);
  const remainingSeconds = totalSeconds % 60;

  if (hours > 0) {
    return `${hours.toString().padStart(2, '0')}:${minutes.toString().padStart(2, '0')}:${remainingSeconds.toString().padStart(2, '0')}`;
  }

  return `${minutes.toString().padStart(2, '0')}:${remainingSeconds.toString().padStart(2, '0')}`;
}

function escapeRegExp(value: string) {
  return value.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

export default MeetingContentGrid;
