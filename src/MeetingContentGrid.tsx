import { useDeferredValue, useState, type ReactNode } from 'react';
import { formatTranscriptDisplay, parseSpeakerTranscript, type TranscriptMessage } from './formatters';

type MeetingContentGridProps = {
  isGeneratingNotes: boolean;
  isSavingNotes: boolean;
  isRecording: boolean;
  isTranscribing: boolean;
  notesDraft: string;
  transcript: string | null;
  onNotesChange: (notes: string) => void;
  onSaveNotes: () => void;
};

function MeetingContentGrid({
  isGeneratingNotes,
  isSavingNotes,
  isRecording,
  isTranscribing,
  notesDraft,
  transcript,
  onNotesChange,
  onSaveNotes,
}: MeetingContentGridProps) {
  const [transcriptSearch, setTranscriptSearch] = useState('');
  const [notesView, setNotesView] = useState<'edit' | 'preview'>('edit');
  const deferredTranscriptSearch = useDeferredValue(transcriptSearch);
  const cleanSearch = deferredTranscriptSearch.trim();
  const speakerMessages = parseSpeakerTranscript(transcript);
  const hasTranscript = Boolean(transcript?.trim());
  const filteredMessages = cleanSearch
    ? speakerMessages.filter((message) => messageMatchesSearch(message, cleanSearch))
    : speakerMessages;
  const transcriptMatchCount = countTranscriptMatches(transcript, cleanSearch);
  const rawTranscriptHasSearchMatch = Boolean(transcript && matchesSearch(transcript, cleanSearch));

  function renderTranscript() {
    if (isTranscribing && !isRecording) {
      return <p className="transcript-status">Transcribing recording with OpenAI...</p>;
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
    <div className="content-grid">
      <article className="content-card transcript-card">
        <div className="card-heading">
          <p className="eyebrow">OpenAI transcript</p>
          <h3>Transcript</h3>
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
        {renderTranscript()}
      </article>

      <article className="content-card notes-card">
        <div className="card-heading split-heading">
          <div>
            <p className="eyebrow">Meeting notes</p>
            <h3>Notes</h3>
            <p className="notes-helper">Generated notes can be edited here before saving.</p>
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
        {notesView === 'preview' ? (
          <MarkdownPreview markdown={notesDraft} isGeneratingNotes={isGeneratingNotes} />
        ) : (
          <textarea
            aria-label="Meeting notes"
            disabled={isGeneratingNotes}
            onChange={(event) => onNotesChange(event.currentTarget.value)}
            placeholder="Generated notes will appear here. You can also write notes manually."
            value={isGeneratingNotes ? 'Generating structured notes with OpenAI...' : notesDraft}
          />
        )}
      </article>
    </div>
  );
}

type MarkdownPreviewProps = {
  isGeneratingNotes: boolean;
  markdown: string;
};

function MarkdownPreview({ isGeneratingNotes, markdown }: MarkdownPreviewProps) {
  if (isGeneratingNotes) {
    return <p className="notes-preview notes-preview-empty">Generating structured notes with OpenAI...</p>;
  }

  if (!markdown.trim()) {
    return <p className="notes-preview notes-preview-empty">Generated notes will appear here.</p>;
  }

  return <div className="notes-preview">{renderMarkdownBlocks(markdown)}</div>;
}

type MarkdownBlock =
  | { type: 'heading'; level: number; text: string }
  | { type: 'paragraph'; text: string }
  | { type: 'list'; ordered: boolean; items: MarkdownListItem[] };

type MarkdownListItem = {
  checked?: boolean;
  text: string;
};

function renderMarkdownBlocks(markdown: string) {
  return parseMarkdownBlocks(markdown).map((block, index) => {
    if (block.type === 'heading') {
      const HeadingTag = `h${Math.min(block.level, 4)}` as 'h1' | 'h2' | 'h3' | 'h4';

      return <HeadingTag key={`${block.text}-${index}`}>{renderInlineMarkdown(block.text)}</HeadingTag>;
    }

    if (block.type === 'list') {
      const ListTag = block.ordered ? 'ol' : 'ul';

      return (
        <ListTag key={`list-${index}`}>
          {block.items.map((item, itemIndex) => (
            <li className={item.checked === undefined ? undefined : 'checklist-item'} key={`${item.text}-${itemIndex}`}>
              {item.checked === undefined ? null : <input checked={item.checked} readOnly type="checkbox" />}
              <span>{renderInlineMarkdown(item.text)}</span>
            </li>
          ))}
        </ListTag>
      );
    }

    return <p key={`${block.text}-${index}`}>{renderInlineMarkdown(block.text)}</p>;
  });
}

function parseMarkdownBlocks(markdown: string): MarkdownBlock[] {
  const blocks: MarkdownBlock[] = [];
  const lines = markdown.replace(/\r\n/g, '\n').split('\n');

  for (let index = 0; index < lines.length; index += 1) {
    const line = lines[index].trim();

    if (!line) {
      continue;
    }

    const headingMatch = line.match(/^(#{1,6})\s+(.+)$/);

    if (headingMatch) {
      blocks.push({ type: 'heading', level: headingMatch[1].length, text: headingMatch[2].trim() });
      continue;
    }

    const listItem = parseMarkdownListItem(line);

    if (listItem) {
      const items: MarkdownListItem[] = [listItem.item];

      while (index + 1 < lines.length) {
        const nextItem = parseMarkdownListItem(lines[index + 1].trim());

        if (!nextItem || nextItem.ordered !== listItem.ordered) {
          break;
        }

        items.push(nextItem.item);
        index += 1;
      }

      blocks.push({ type: 'list', ordered: listItem.ordered, items });
      continue;
    }

    const paragraphLines = [line];

    while (index + 1 < lines.length) {
      const nextLine = lines[index + 1].trim();

      if (!nextLine || nextLine.match(/^(#{1,6})\s+(.+)$/) || parseMarkdownListItem(nextLine)) {
        break;
      }

      paragraphLines.push(nextLine);
      index += 1;
    }

    blocks.push({ type: 'paragraph', text: paragraphLines.join(' ') });
  }

  return blocks;
}

function parseMarkdownListItem(line: string): { ordered: boolean; item: MarkdownListItem } | null {
  const unorderedMatch = line.match(/^-\s+(?:\[([ xX])]\s+)?(.+)$/);

  if (unorderedMatch) {
    const checkedMark = unorderedMatch[1];

    return {
      ordered: false,
      item: {
        checked: checkedMark === undefined ? undefined : checkedMark.toLocaleLowerCase() === 'x',
        text: unorderedMatch[2].trim(),
      },
    };
  }

  const orderedMatch = line.match(/^\d+[.)]\s+(.+)$/);

  if (orderedMatch) {
    return { ordered: true, item: { text: orderedMatch[1].trim() } };
  }

  return null;
}

function renderInlineMarkdown(text: string) {
  const parts = text.split(/(\*\*[^*]+\*\*|`[^`]+`)/g).filter(Boolean);

  return parts.map((part, index): ReactNode => {
    if (part.startsWith('**') && part.endsWith('**')) {
      return <strong key={`${part}-${index}`}>{part.slice(2, -2)}</strong>;
    }

    if (part.startsWith('`') && part.endsWith('`')) {
      return <code key={`${part}-${index}`}>{part.slice(1, -1)}</code>;
    }

    return part;
  });
}

type TranscriptThreadProps = {
  messages: TranscriptMessage[];
  searchQuery: string;
};

function TranscriptThread({ messages, searchQuery }: TranscriptThreadProps) {
  const speakers = Array.from(new Set(messages.map((message) => message.speaker)));

  return (
    <div className="transcript-thread" aria-label="Speaker-aware transcript">
      {messages.map((message, index) => {
        const speakerIndex = speakers.indexOf(message.speaker) % 6;
        const speakerInitial = message.speaker.trim().charAt(0).toUpperCase() || '?';

        return (
          <section className={`transcript-message speaker-theme-${speakerIndex}`} key={`${message.timestamp}-${index}`}>
            <div className="speaker-avatar" aria-hidden="true">
              {speakerInitial}
            </div>
            <div className="message-content">
              <div className="message-meta">
                <span className="speaker-name">
                  <HighlightedText query={searchQuery} text={message.speaker} />
                </span>
                <time className="message-time">
                  <HighlightedText query={searchQuery} text={message.timestamp} />
                </time>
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
  return [message.timestamp, message.speaker, message.text].some((value) => matchesSearch(value, query));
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

function escapeRegExp(value: string) {
  return value.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

export default MeetingContentGrid;
