import { useEffect, useRef, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { WHISPERX_SETUP_PROGRESS_EVENT } from './events';
import type { ExportAction } from './exportTypes';
import { formatMeetingMarkdown } from './formatters';
import DashboardView from './DashboardView';
import HistoryView from './HistoryView';
import MeetingContentGrid from './MeetingContentGrid';
import MeetingHeader from './MeetingHeader';
import MeetingSidebar from './MeetingSidebar';
import Modal from './Modal';
import RecordingControls from './RecordingControls';
import SettingsView from './SettingsView';
import { useTranscriptionEvents } from './useTranscriptionEvents';
import {
  createMeeting as createMeetingCommand,
  checkWhisperXStatus,
  deleteMeeting,
  generateNotes as generateNotesCommand,
  getMeeting,
  listInputDevices,
  listMeetings,
  saveAudioFile,
  saveNotesMarkdown,
  saveTranscriptText,
  setupWhisperX,
  startRecording as startRecordingCommand,
  stopRecording as stopRecordingCommand,
  transcribeMeeting as transcribeMeetingCommand,
  updateMeetingTitle,
  updateNotes,
  type InputDeviceInfo,
  type MeetingDetail,
  type MeetingSummary,
  type TranscriptionModel,
  type WhisperXDevice,
  type WhisperXSetupProgressEvent,
  type WhisperXStatus,
} from './tauriApi';
import type { ActiveView } from './viewTypes';

const SETTINGS_STORAGE_KEYS = {
  inputDeviceName: 'my-note-taker.inputDeviceName',
  transcriptionModel: 'my-note-taker.transcriptionModel',
  transcriptionPrompt: 'my-note-taker.transcriptionPrompt',
  whisperXDevice: 'my-note-taker.whisperXDevice',
};

const TRANSCRIPTION_MODELS: TranscriptionModel[] = [
  'whisperx',
  'gpt-4o-transcribe',
  'gpt-4o-transcribe-diarize',
  'whisper-1',
];

function loadStringSetting(key: string) {
  try {
    return window.localStorage.getItem(key) ?? '';
  } catch {
    return '';
  }
}

function loadTranscriptionModelSetting(): TranscriptionModel {
  const storedModel = loadStringSetting(SETTINGS_STORAGE_KEYS.transcriptionModel);

  if (TRANSCRIPTION_MODELS.includes(storedModel as TranscriptionModel)) {
    return storedModel as TranscriptionModel;
  }

  return 'gpt-4o-transcribe';
}

function loadWhisperXDeviceSetting(): WhisperXDevice {
  const storedDevice = loadStringSetting(SETTINGS_STORAGE_KEYS.whisperXDevice);

  return storedDevice === 'cuda' ? 'cuda' : 'cpu';
}

function App() {
  const [meetings, setMeetings] = useState<MeetingSummary[]>([]);
  const [selectedMeeting, setSelectedMeeting] = useState<MeetingDetail | null>(null);
  const [notesDraft, setNotesDraft] = useState('');
  const [isNotesDirty, setIsNotesDirty] = useState(false);
  const [titleDraft, setTitleDraft] = useState('');
  const [isLoading, setIsLoading] = useState(true);
  const [isSavingNotes, setIsSavingNotes] = useState(false);
  const [isEditingTitle, setIsEditingTitle] = useState(false);
  const [isSavingTitle, setIsSavingTitle] = useState(false);
  const [isCreateMeetingOpen, setIsCreateMeetingOpen] = useState(false);
  const [newMeetingTitle, setNewMeetingTitle] = useState('Untitled meeting');
  const [isCreatingMeeting, setIsCreatingMeeting] = useState(false);
  const [isDeleteMeetingOpen, setIsDeleteMeetingOpen] = useState(false);
  const [isRecordingActionPending, setIsRecordingActionPending] = useState(false);
  const [isDeletingMeeting, setIsDeletingMeeting] = useState(false);
  const [transcribingMeetingIds, setTranscribingMeetingIds] = useState<string[]>([]);
  const [isGeneratingNotes, setIsGeneratingNotes] = useState(false);
  const [exportMessage, setExportMessage] = useState<string | null>(null);
  const [pendingExportAction, setPendingExportAction] = useState<ExportAction | null>(null);
  const [isExportMenuOpen, setIsExportMenuOpen] = useState(false);
  const [inputDevices, setInputDevices] = useState<InputDeviceInfo[]>([]);
  const [whisperXStatus, setWhisperXStatus] = useState<WhisperXStatus | null>(null);
  const [whisperXSetupProgress, setWhisperXSetupProgress] = useState<WhisperXSetupProgressEvent | null>(null);
  const [whisperXSetupLogs, setWhisperXSetupLogs] = useState<string[]>([]);
  const [isSettingUpWhisperX, setIsSettingUpWhisperX] = useState(false);
  const [selectedInputDeviceName, setSelectedInputDeviceName] = useState(() =>
    loadStringSetting(SETTINGS_STORAGE_KEYS.inputDeviceName),
  );
  const [selectedTranscriptionModel, setSelectedTranscriptionModel] =
    useState<TranscriptionModel>(loadTranscriptionModelSetting);
  const [selectedWhisperXDevice, setSelectedWhisperXDevice] =
    useState<WhisperXDevice>(loadWhisperXDeviceSetting);
  const [transcriptionPrompt, setTranscriptionPrompt] = useState(() =>
    loadStringSetting(SETTINGS_STORAGE_KEYS.transcriptionPrompt),
  );
  const [activeView, setActiveView] = useState<ActiveView>('dashboard');
  const [error, setError] = useState<string | null>(null);
  const selectedMeetingIdRef = useRef<string | null>(null);
  const isNotesDirtyRef = useRef(false);

  useEffect(() => {
    void loadMeetings();
    void loadInputDevices();
    void loadWhisperXStatus();
  }, []);

  useEffect(() => {
    let isMounted = true;
    let unlisten: (() => void) | null = null;

    void listen<WhisperXSetupProgressEvent>(WHISPERX_SETUP_PROGRESS_EVENT, (event) => {
      const progress = event.payload;
      setWhisperXSetupProgress(progress);
      setWhisperXSetupLogs((logs) => [...logs, progress.message].slice(-12));

      if (progress.done) {
        setIsSettingUpWhisperX(false);
        void loadWhisperXStatus();
      }
    }).then((cleanup) => {
      if (isMounted) {
        unlisten = cleanup;
      } else {
        cleanup();
      }
    }).catch((err) => setError(String(err)));

    return () => {
      isMounted = false;
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    selectedMeetingIdRef.current = selectedMeeting?.id ?? null;
  }, [selectedMeeting?.id]);

  useEffect(() => {
    isNotesDirtyRef.current = isNotesDirty;
  }, [isNotesDirty]);

  useEffect(() => {
    try {
      window.localStorage.setItem(SETTINGS_STORAGE_KEYS.inputDeviceName, selectedInputDeviceName);
    } catch {
      // Settings persistence is best-effort; transcription should still work without it.
    }
  }, [selectedInputDeviceName]);

  useEffect(() => {
    try {
      window.localStorage.setItem(SETTINGS_STORAGE_KEYS.transcriptionModel, selectedTranscriptionModel);
    } catch {
      // Settings persistence is best-effort; transcription should still work without it.
    }
  }, [selectedTranscriptionModel]);

  useEffect(() => {
    try {
      window.localStorage.setItem(SETTINGS_STORAGE_KEYS.transcriptionPrompt, transcriptionPrompt);
    } catch {
      // Settings persistence is best-effort; transcription should still work without it.
    }
  }, [transcriptionPrompt]);

  useEffect(() => {
    try {
      window.localStorage.setItem(SETTINGS_STORAGE_KEYS.whisperXDevice, selectedWhisperXDevice);
    } catch {
      // Settings persistence is best-effort; transcription should still work without it.
    }
  }, [selectedWhisperXDevice]);

  useTranscriptionEvents({
    selectedMeetingIdRef,
    loadMeeting: (meetingId, options) => {
      void loadMeeting(meetingId, options);
    },
    loadMeetings: (nextSelectedId) => {
      void loadMeetings(nextSelectedId);
    },
    setError,
    setTranscribingMeetingIds,
  });

  function markTranscriptionStarted(meetingId: string) {
    setTranscribingMeetingIds((meetingIds) =>
      meetingIds.includes(meetingId) ? meetingIds : [...meetingIds, meetingId],
    );
  }

  function markTranscriptionFinished(meetingId: string) {
    setTranscribingMeetingIds((meetingIds) => meetingIds.filter((id) => id !== meetingId));
  }

  async function loadInputDevices() {
    try {
      const devices = await listInputDevices();
      setInputDevices(devices);
      setSelectedInputDeviceName((currentDeviceName) => {
        if (devices.some((device) => device.name === currentDeviceName)) {
          return currentDeviceName;
        }

        return devices.find((device) => device.isDefault)?.name ?? devices[0]?.name ?? '';
      });
    } catch (err) {
      setError(String(err));
    }
  }

  async function loadWhisperXStatus() {
    try {
      setWhisperXStatus(await checkWhisperXStatus());
    } catch (err) {
      setWhisperXStatus(null);
      setError(String(err));
    }
  }

  async function installWhisperX() {
    try {
      setIsSettingUpWhisperX(true);
      setError(null);
      setWhisperXSetupProgress({
        phase: 'starting',
        message: 'Starting WhisperX setup',
        done: false,
        success: false,
        error: null,
      });
      setWhisperXSetupLogs(['Starting WhisperX setup']);
      setWhisperXStatus(await setupWhisperX());
    } catch (err) {
      const message = String(err);
      setError(String(err));
      setWhisperXSetupProgress({
        phase: 'failed',
        message,
        done: true,
        success: false,
        error: message,
      });
      setWhisperXSetupLogs((logs) => [...logs, message].slice(-12));
    } finally {
      setIsSettingUpWhisperX(false);
    }
  }

  async function loadMeetings(nextSelectedId?: string, keepCurrentSelection = true) {
    try {
      setError(null);
      const loadedMeetings = await listMeetings();
      setMeetings(loadedMeetings);

      const currentSelectedId = selectedMeetingIdRef.current;
      const meetingId = nextSelectedId ?? (keepCurrentSelection ? currentSelectedId ?? undefined : undefined) ?? loadedMeetings[0]?.id;

      if (meetingId) {
        await loadMeeting(meetingId, {
          activateView: nextSelectedId !== undefined,
          preserveDirtyNotes: meetingId === currentSelectedId,
        });
      } else {
        clearSelectedMeeting();
      }
    } catch (err) {
      setError(String(err));
    } finally {
      setIsLoading(false);
    }
  }

  function clearSelectedMeeting() {
    setSelectedMeeting(null);
    setNotesDraft('');
    setIsNotesDirty(false);
    setTitleDraft('');
    setIsEditingTitle(false);
  }

  async function loadMeeting(meetingId: string, options: { activateView?: boolean; preserveDirtyNotes?: boolean } = {}) {
    const previousMeetingId = selectedMeetingIdRef.current;

    if (previousMeetingId && previousMeetingId !== meetingId && isNotesDirtyRef.current) {
      const shouldDiscard = window.confirm('Discard unsaved notes and switch meetings?');

      if (!shouldDiscard) {
        return;
      }
    }

    selectedMeetingIdRef.current = meetingId;

    try {
      setError(null);
      setExportMessage(null);
      setIsExportMenuOpen(false);
      if (options.activateView !== false) {
        setActiveView('meeting');
      }
      const meeting = await getMeeting(meetingId);
      if (selectedMeetingIdRef.current !== meetingId) {
        return;
      }
      setSelectedMeeting(meeting);
      if (!(options.preserveDirtyNotes && isNotesDirtyRef.current)) {
        setNotesDraft(meeting.notes ?? '');
        setIsNotesDirty(false);
      }
      setTitleDraft(meeting.title);
      setIsEditingTitle(false);
    } catch (err) {
      selectedMeetingIdRef.current = previousMeetingId;
      setError(String(err));
    }
  }

  function openCreateMeetingDialog() {
    setNewMeetingTitle('Untitled meeting');
    setIsCreateMeetingOpen(true);
  }

  function closeCreateMeetingDialog() {
    if (!isCreatingMeeting) {
      setIsCreateMeetingOpen(false);
    }
  }

  function openDeleteMeetingDialog() {
    if (!selectedMeeting || isRecording) {
      return;
    }

    setIsDeleteMeetingOpen(true);
  }

  function closeDeleteMeetingDialog() {
    if (!isDeletingMeeting) {
      setIsDeleteMeetingOpen(false);
    }
  }

  async function createMeetingFromTitle(title: string) {
    if (!title) {
      return false;
    }

    try {
      setIsCreatingMeeting(true);
      setError(null);
      const meeting = await createMeetingCommand(title);
      await loadMeetings(meeting.id);
      return true;
    } catch (err) {
      setError(String(err));
      return false;
    } finally {
      setIsCreatingMeeting(false);
    }
  }

  async function createMeeting(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();

    const title = newMeetingTitle.trim();
    const wasCreated = await createMeetingFromTitle(title);

    if (wasCreated) {
      setIsCreateMeetingOpen(false);
    }
  }

  async function saveNotes() {
    if (!selectedMeeting) {
      return;
    }

    try {
      setIsSavingNotes(true);
      setError(null);
      const meetingId = selectedMeeting.id;
      const meeting = await updateNotes(meetingId, notesDraft);
      if (selectedMeetingIdRef.current !== meetingId) {
        return;
      }
      setSelectedMeeting(meeting);
      setNotesDraft(meeting.notes ?? '');
      setIsNotesDirty(false);
    } catch (err) {
      setError(String(err));
    } finally {
      setIsSavingNotes(false);
    }
  }

  function startEditingTitle() {
    if (!selectedMeeting) {
      return;
    }

    setTitleDraft(selectedMeeting.title);
    setIsEditingTitle(true);
  }

  function cancelEditingTitle() {
    setTitleDraft(selectedMeeting?.title ?? '');
    setIsEditingTitle(false);
  }

  async function saveMeetingTitle(event?: React.FormEvent<HTMLFormElement>) {
    event?.preventDefault();

    if (!selectedMeeting) {
      return;
    }

    const title = titleDraft.trim();

    if (!title) {
      setError('Meeting title cannot be empty');
      return;
    }

    try {
      setIsSavingTitle(true);
      setError(null);
      const meetingId = selectedMeeting.id;
      const meeting = await updateMeetingTitle(meetingId, title);
      if (selectedMeetingIdRef.current !== meetingId) {
        return;
      }
      setSelectedMeeting(meeting);
      setTitleDraft(meeting.title);
      setIsEditingTitle(false);
      await loadMeetings(meeting.id);
    } catch (err) {
      setError(String(err));
    } finally {
      setIsSavingTitle(false);
    }
  }

  async function deleteSelectedMeeting() {
    if (!selectedMeeting || isRecording) {
      return;
    }

    try {
      setIsDeletingMeeting(true);
      setError(null);
      await deleteMeeting(selectedMeeting.id);
      await loadMeetings(undefined, false);
      setIsDeleteMeetingOpen(false);
    } catch (err) {
      setError(String(err));
    } finally {
      setIsDeletingMeeting(false);
    }
  }

  async function startRecording() {
    if (!selectedMeeting) {
      return;
    }

    try {
      setIsRecordingActionPending(true);
      setError(null);
      const meetingId = selectedMeeting.id;
      const meeting = await startRecordingCommand(meetingId, selectedInputDeviceName || null);
      if (selectedMeetingIdRef.current !== meetingId) {
        return;
      }
      setSelectedMeeting(meeting);
      await loadMeetings(meeting.id);
    } catch (err) {
      setError(String(err));
    } finally {
      setIsRecordingActionPending(false);
    }
  }

  async function stopRecording() {
    if (!selectedMeeting) {
      return;
    }

    try {
      setIsRecordingActionPending(true);
      setError(null);
      const meetingId = selectedMeeting.id;
      markTranscriptionStarted(meetingId);
      const prompt = transcriptionPrompt.trim() || null;
      const meeting = await stopRecordingCommand(meetingId, selectedTranscriptionModel, prompt, selectedWhisperXDevice);
      if (selectedMeetingIdRef.current !== meetingId) {
        return;
      }
      setSelectedMeeting(meeting);
      await loadMeetings(meeting.id);
    } catch (err) {
      setError(String(err));
      markTranscriptionFinished(selectedMeeting.id);
    } finally {
      setIsRecordingActionPending(false);
    }
  }

  async function transcribeMeeting() {
    if (!selectedMeeting) {
      return;
    }

    try {
      setError(null);
      const meetingId = selectedMeeting.id;
      markTranscriptionStarted(meetingId);
      const prompt = transcriptionPrompt.trim() || null;
      const meeting = await transcribeMeetingCommand(meetingId, selectedTranscriptionModel, prompt, selectedWhisperXDevice);
      if (selectedMeetingIdRef.current !== meetingId) {
        return;
      }
      setSelectedMeeting(meeting);
      await loadMeetings(meeting.id);
    } catch (err) {
      setError(String(err));
    } finally {
      markTranscriptionFinished(selectedMeeting.id);
    }
  }

  async function generateNotes() {
    if (!selectedMeeting) {
      return;
    }

    try {
      setIsGeneratingNotes(true);
      setError(null);
      const meetingId = selectedMeeting.id;
      const meeting = await generateNotesCommand(meetingId);
      if (selectedMeetingIdRef.current !== meetingId) {
        return;
      }
      setSelectedMeeting(meeting);
      setNotesDraft(meeting.notes ?? '');
      setIsNotesDirty(false);
      await loadMeetings(meeting.id);
    } catch (err) {
      setError(String(err));
    } finally {
      setIsGeneratingNotes(false);
    }
  }

  async function copyNotesToClipboard() {
    if (!notesDraft.trim()) {
      return;
    }

    try {
      setPendingExportAction('copy-notes');
      setIsExportMenuOpen(false);
      setError(null);
      setExportMessage(null);
      await navigator.clipboard.writeText(notesDraft);
      setExportMessage('Copied notes to clipboard.');
    } catch (err) {
      setError(`Could not copy notes: ${String(err)}`);
    } finally {
      setPendingExportAction(null);
    }
  }

  async function exportNotesMarkdown() {
    if (!selectedMeeting || !notesDraft.trim()) {
      return;
    }

    try {
      setPendingExportAction('export-notes');
      setIsExportMenuOpen(false);
      setError(null);
      setExportMessage(null);
      const savedPath = await saveNotesMarkdown(selectedMeeting.id, formatMeetingMarkdown(selectedMeeting, notesDraft));
      setExportMessage(`Saved notes to ${savedPath}`);
    } catch (err) {
      setError(String(err));
    } finally {
      setPendingExportAction(null);
    }
  }

  async function downloadTranscriptText() {
    if (!selectedMeeting?.transcript) {
      return;
    }

    try {
      setPendingExportAction('download-transcript');
      setIsExportMenuOpen(false);
      setError(null);
      setExportMessage(null);
      const savedPath = await saveTranscriptText(selectedMeeting.id);
      setExportMessage(`Saved transcript to ${savedPath}`);
    } catch (err) {
      setError(String(err));
    } finally {
      setPendingExportAction(null);
    }
  }

  async function downloadAudio() {
    if (!selectedMeeting?.audioPath) {
      return;
    }

    try {
      setPendingExportAction('download-audio');
      setIsExportMenuOpen(false);
      setError(null);
      setExportMessage(null);
      const savedPath = await saveAudioFile(selectedMeeting.id);
      setExportMessage(`Saved audio to ${savedPath}`);
    } catch (err) {
      setError(String(err));
    } finally {
      setPendingExportAction(null);
    }
  }

  const isRecording = selectedMeeting?.status === 'recording';
  const isSelectedMeetingTranscribing = selectedMeeting
    ? transcribingMeetingIds.includes(selectedMeeting.id)
    : false;
  const canTranscribe = Boolean(selectedMeeting?.audioPath) && !isRecording;
  const canGenerateNotes = Boolean(selectedMeeting?.transcript) && !isGeneratingNotes && !isSelectedMeetingTranscribing;
  const hasNotes = Boolean(notesDraft.trim());
  const selectedInputDevice = inputDevices.find((device) => device.name === selectedInputDeviceName);
  const selectedInputConfig = selectedInputDevice?.defaultConfig;
  const canRecord = Boolean(selectedMeeting && selectedInputDevice && !selectedInputDevice.error && selectedInputConfig);

  return (
    <main className="app-shell">
      <MeetingSidebar
        activeView={activeView}
        onCreateMeeting={openCreateMeetingDialog}
        onSelectDashboard={() => setActiveView('dashboard')}
        onSelectHistory={() => setActiveView('history')}
        onSelectSettings={() => setActiveView('settings')}
      />

      <section className="meeting-detail" aria-label="Selected meeting">
        {error ? <div className="error-banner" role="alert">{error}</div> : null}

        {activeView === 'dashboard' ? (
          <DashboardView
            inputDevices={inputDevices}
            isCreatingMeeting={isCreatingMeeting}
            onCreateMeeting={createMeetingFromTitle}
            onSelectInputDevice={setSelectedInputDeviceName}
            selectedInputDeviceName={selectedInputDeviceName}
          />
        ) : activeView === 'history' ? (
          <HistoryView
            isLoading={isLoading}
            meetings={meetings}
            onCreateMeeting={openCreateMeetingDialog}
            onOpenMeeting={loadMeeting}
          />
        ) : activeView === 'settings' ? (
          <SettingsView
            inputDevices={inputDevices}
            isRecording={isRecording}
            isRecordingActionPending={isRecordingActionPending}
            isSettingUpWhisperX={isSettingUpWhisperX}
            onRefreshInputDevices={loadInputDevices}
            onRefreshWhisperXStatus={loadWhisperXStatus}
            onSelectInputDevice={setSelectedInputDeviceName}
            onSelectTranscriptionModel={setSelectedTranscriptionModel}
            onSelectWhisperXDevice={setSelectedWhisperXDevice}
            onSetupWhisperX={installWhisperX}
            onTranscriptionPromptChange={setTranscriptionPrompt}
            selectedInputDeviceName={selectedInputDeviceName}
            selectedTranscriptionModel={selectedTranscriptionModel}
            selectedWhisperXDevice={selectedWhisperXDevice}
            transcriptionPrompt={transcriptionPrompt}
            whisperXSetupLogs={whisperXSetupLogs}
            whisperXSetupProgress={whisperXSetupProgress}
            whisperXStatus={whisperXStatus}
          />
        ) : !selectedMeeting ? (
          <div className="empty-state">
            <p className="eyebrow">Meeting</p>
            <h2>No meeting selected</h2>
            <p>Open a saved session from History or start a new one from Dashboard.</p>
            <button className="primary-action" onClick={() => setActiveView('dashboard')} type="button">
              Go to Dashboard
            </button>
          </div>
        ) : (
          <div className="meeting-session">
            <MeetingHeader
              hasNotes={hasNotes}
              isDeletingMeeting={isDeletingMeeting}
              isEditingTitle={isEditingTitle}
              isExportMenuOpen={isExportMenuOpen}
              isRecording={isRecording}
              isSavingTitle={isSavingTitle}
              meeting={selectedMeeting}
              onCancelEditingTitle={cancelEditingTitle}
              onCopyNotes={copyNotesToClipboard}
              onDeleteMeeting={openDeleteMeetingDialog}
              onDownloadAudio={downloadAudio}
              onDownloadTranscript={downloadTranscriptText}
              onExportNotes={exportNotesMarkdown}
              onSaveTitle={saveMeetingTitle}
              onStartEditingTitle={startEditingTitle}
              onTitleDraftChange={setTitleDraft}
              onToggleExportMenu={() => setIsExportMenuOpen((isOpen) => !isOpen)}
              pendingExportAction={pendingExportAction}
              titleDraft={titleDraft}
            />

            <RecordingControls
              canGenerateNotes={canGenerateNotes}
              canRecord={canRecord}
              canTranscribe={canTranscribe}
              durationSeconds={selectedMeeting.durationSeconds}
              isGeneratingNotes={isGeneratingNotes}
              isRecording={isRecording}
              isRecordingActionPending={isRecordingActionPending}
              isTranscribing={isSelectedMeetingTranscribing}
              onGenerateNotes={generateNotes}
              onStartRecording={startRecording}
              onStopRecording={stopRecording}
              onTranscribeMeeting={transcribeMeeting}
              selectedInputDeviceName={selectedInputDevice?.name ?? null}
            />
            {exportMessage ? <p className="export-status" role="status" aria-live="polite">{exportMessage}</p> : null}

            <MeetingContentGrid
              isGeneratingNotes={isGeneratingNotes}
              isRecording={isRecording}
              isSavingNotes={isSavingNotes}
              isTranscribing={isSelectedMeetingTranscribing}
              notesDraft={notesDraft}
              onNotesChange={(notes) => {
                setNotesDraft(notes);
                setIsNotesDirty(true);
              }}
              onSaveNotes={saveNotes}
              transcript={selectedMeeting.transcript}
              transcriptSegments={selectedMeeting.transcriptSegments}
            />
          </div>
        )}
      </section>

      <Modal
        isOpen={isCreateMeetingOpen}
        onClose={closeCreateMeetingDialog}
        onSubmit={createMeeting}
        titleId="create-meeting-title"
      >
        <div className="modal-heading">
          <p className="eyebrow">New meeting</p>
          <h2 id="create-meeting-title">Name this session</h2>
          <p>Give the meeting a title before recording or taking notes.</p>
        </div>

        <label className="modal-field">
          <span>Meeting title</span>
          <input
            autoFocus
            onChange={(event) => setNewMeetingTitle(event.currentTarget.value)}
            type="text"
            value={newMeetingTitle}
          />
        </label>

        <div className="modal-actions">
          <button className="secondary-action" onClick={closeCreateMeetingDialog} type="button">
            Cancel
          </button>
          <button className="primary-action" disabled={isCreatingMeeting || !newMeetingTitle.trim()} type="submit">
            {isCreatingMeeting ? 'Creating...' : 'Create meeting'}
          </button>
        </div>
      </Modal>

      <Modal isOpen={isDeleteMeetingOpen} onClose={closeDeleteMeetingDialog} titleId="delete-meeting-title">
        <div className="modal-heading">
          <p className="eyebrow">Delete meeting</p>
          <h2 id="delete-meeting-title">Delete this session?</h2>
          <p>
            {selectedMeeting ? `"${selectedMeeting.title}" will be permanently deleted. This cannot be undone.` : null}
          </p>
        </div>

        <div className="modal-actions">
          <button className="secondary-action" disabled={isDeletingMeeting} onClick={closeDeleteMeetingDialog} type="button">
            Cancel
          </button>
          <button className="danger-action" disabled={isDeletingMeeting} onClick={deleteSelectedMeeting} type="button">
            {isDeletingMeeting ? 'Deleting...' : 'Delete meeting'}
          </button>
        </div>
      </Modal>
    </main>
  );
}

export default App;
