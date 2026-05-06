import { AppLayout } from '@/app/ui/AppLayout';
import { QuitConfirmModal } from '@/app/ui/QuitConfirmModal';
import { ResetSettingsConfirmModal } from '@/app/ui/ResetSettingsConfirmModal';
import { AppSelectModal } from '@/features/appSelection/ui/AppSelectModal';
import { RecorderMain } from '@/features/recorder/ui/RecorderScreen';
import { RecorderSidebar } from '@/features/recorder/ui/recorder/RecorderSidebar';
import { TranscriptionMain } from '@/features/transcription/ui/TranscriptionMain';
import { TranscriptionSidebarContent } from '@/features/transcription/ui/TranscriptionSidebarContent';
import { ErrorBoundary } from '@/shared/ui/ErrorBoundary';
import { ToastStack } from '@/shared/ui/ToastStack';
import { useAppModel } from './useAppModel';

function App() {
    const model = useAppModel();

    return (
        <ErrorBoundary title={model.errorBoundary.title}>
            <div className="h-full relative">
                <AppLayout
                    mode={model.mode.value}
                    onChangeMode={model.mode.set}
                    debugLogEnabled={model.recorderScreen.settings.debugLogEnabled}
                    onToggleDebugLog={model.recorderScreen.actions.onToggleDebugLog}
                    onResetSettings={model.globalActions.onResetSettings}
                    onQuit={model.globalActions.onQuit}
                    sidebarContent={
                        model.mode.value === 'record' ? (
                            <RecorderSidebar
                                settings={model.recorderScreen.settings}
                                data={model.recorderScreen.data}
                                actions={model.recorderScreen.actions}
                            />
                        ) : (
                            <TranscriptionSidebarContent
                                data={model.transcriptionSidebar.data}
                                actions={model.transcriptionSidebar.actions}
                            />
                        )
                    }
                    mainContent={
                        model.mode.value === 'record' ? (
                            <RecorderMain
                                settings={model.recorderScreen.settings}
                                data={model.recorderScreen.data}
                                actions={model.recorderScreen.actions}
                            />
                        ) : (
                            <TranscriptionMain
                                data={model.transcriptionMain.data}
                                actions={model.transcriptionMain.actions}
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
                <ToastStack
                    toasts={model.toastStack.toasts}
                    onDismiss={model.toastStack.onDismiss}
                />
            </div>
        </ErrorBoundary>
    );
}

export default App;
