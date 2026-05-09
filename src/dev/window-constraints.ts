import tauriConf from '../../src-tauri/tauri.conf.json';

const mainWindow = tauriConf.app.windows.find((w) => w.label === 'main');

if (!mainWindow) {
    throw new Error('tauri.conf.json: main window definition missing');
}

export const WINDOW_MIN_WIDTH: number = mainWindow.minWidth;
export const WINDOW_MIN_HEIGHT: number = mainWindow.minHeight;
export const WINDOW_INITIAL_WIDTH: number = mainWindow.width;
export const WINDOW_INITIAL_HEIGHT: number = mainWindow.height;
