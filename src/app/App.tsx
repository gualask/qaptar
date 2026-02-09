import { AppLayout } from "@/app/ui/AppLayout";
import { RecorderMain } from "@/features/recorder/ui/RecorderScreen";
import { RecorderSidebar } from "@/features/recorder/ui/recorder/RecorderSidebar";
import { AppSelectModal } from "@/features/appSelection/ui/AppSelectModal";
import { ErrorBoundary } from "@/shared/ui/ErrorBoundary";
import { ToastStack } from "@/shared/ui/ToastStack";
import { useAppModel } from "./useAppModel";
import { TranscriptionSidebarContent } from "@/features/transcription/ui/TranscriptionSidebarContent";
import { TranscriptionMain } from "@/features/transcription/ui/TranscriptionMain";
import { QuitConfirmModal } from "@/app/ui/QuitConfirmModal";
import { ResetSettingsConfirmModal } from "@/app/ui/ResetSettingsConfirmModal";

function App() {
  const model = useAppModel();

  return (
    <ErrorBoundary title={model.errorBoundary.title}>
      <div className="h-full relative">
        <AppLayout
          mode={model.mode.value}
          onChangeMode={model.mode.set}
          onResetSettings={model.globalActions.onResetSettings}
          onQuit={model.globalActions.onQuit}
          sidebarContent={
            model.mode.value === "record" ? (
              <RecorderSidebar
                settings={model.recorderScreen.settings}
                data={model.recorderScreen.data}
                actions={model.recorderScreen.actions}
              />
            ) : (
              <TranscriptionSidebarContent
                data={{
                  wavPath: model.transcription.draft.wavPath,
                  modelRepoId: model.transcription.draft.modelRepoId,
                  modelRevision: model.transcription.draft.modelRevision,
                  language: model.transcription.draft.language,
                  returnTimestamps: model.transcription.draft.returnTimestamps,
                  modelDownload: model.transcription.modelDownload,
                }}
                actions={{
                  onChooseWav: model.transcription.actions.chooseWav,
                  onClearWav: () => model.transcription.actions.setWavPath(null),
                  onChangeModelRepoId: model.transcription.actions.setModelRepoId,
                  onChangeModelRevision: model.transcription.actions.setModelRevision,
                  onChangeLanguage: model.transcription.actions.setLanguage,
                  onChangeReturnTimestamps: model.transcription.actions.setReturnTimestamps,
                }}
              />
            )
          }
          mainContent={
            model.mode.value === "record" ? (
              <RecorderMain
                settings={model.recorderScreen.settings}
                data={model.recorderScreen.data}
                actions={model.recorderScreen.actions}
              />
            ) : (
              <TranscriptionMain
                data={{
                  state: model.transcription.state,
                  progress: model.transcription.progress,
                  runStatePath: model.transcription.runStatePath,
                  finalTxtPath: model.transcription.finalTxtPath,
                  recordingState: model.recorderScreen.data.recordingState,
                  logs: model.transcription.logs,
                  canStart: model.transcription.canStart,
                  hasExistingRun: model.transcription.hasExistingRun,
                  selectedWavPath: model.transcription.draft.wavPath,
                  liveChunks: model.transcription.liveChunks,
                  runSummary: model.transcription.runSummary,
                  runsQuery: model.transcription.runsQuery,
                  runs: model.transcription.runs,
                  resumeRedo: model.transcription.resumeRedo,
                  resumeRedoError: model.transcription.resumeRedoError,
                }}
                actions={{
                  onStart: model.transcription.actions.start,
                  onCancel: model.transcription.actions.cancel,
                  onStopRecording: model.recorderScreen.actions.onStop,
                  onCopyRunStatePath: () => {
                    const p = model.transcription.runStatePath;
                    if (!p) return;
                    void navigator.clipboard.writeText(p);
                  },
                  onOpenRunState: model.transcription.actions.openRunState,
                  onOpenFinalTxt: model.transcription.actions.openFinalTxt,
                  onOpenRunsDir: model.transcription.actions.openRunsDir,
                  onReleaseResources: model.transcription.actions.releaseResources,
                  onChooseRunState: model.transcription.actions.chooseRunState,
                  onClearLogs: model.transcription.actions.clearLogs,
                  onChangeResumeRedo: model.transcription.actions.setResumeRedo,
                  onResume: model.transcription.actions.resume,
                  onRedoChunk: model.transcription.actions.redoChunk,
                  onChangeRunsQuery: model.transcription.actions.setRunsQuery,
                  onRefreshRuns: model.transcription.actions.refreshRuns,
                  onSelectRun: model.transcription.actions.selectRun,
                  onDeleteRun: model.transcription.actions.deleteRun,
                  onCleanOldRuns: model.transcription.actions.cleanOldRuns,
                }}
              />
            )
          }
        />
        <AppSelectModal
          open={model.appSelectModal.open}
          recordingState={model.appSelectModal.recordingState}
          onClose={model.appSelectModal.onClose}
          onStart={model.appSelectModal.onStart}
          onCancel={model.appSelectModal.onCancel}
        />
        <QuitConfirmModal
          open={model.quitDialog.open}
          quitting={model.quitDialog.quitting}
          busy={model.quitDialog.busy}
          onCancelAndQuit={model.quitDialog.actions.cancelAndQuit}
          onKeepRunning={model.quitDialog.actions.keepRunning}
        />
        <ResetSettingsConfirmModal
          open={model.resetSettingsDialog.open}
          resetting={model.resetSettingsDialog.resetting}
          onCancel={model.resetSettingsDialog.actions.close}
          onConfirm={model.resetSettingsDialog.actions.confirm}
        />
        <ToastStack toasts={model.toastStack.toasts} onDismiss={model.toastStack.onDismiss} />
      </div>
    </ErrorBoundary>
  );
}

export default App;
