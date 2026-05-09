export type OpenDialogOptions = {
    directory?: boolean;
    multiple?: boolean;
    title?: string;
    defaultPath?: string;
    filters?: Array<{ name: string; extensions: string[] }>;
};

export type OpenDialogResult = string | string[] | null;

export type Unlisten = () => void;

export interface TauriBridge {
    invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T>;
    listen<T>(event: string, handler: (payload: T) => void): Promise<Unlisten>;

    openDialog(options: OpenDialogOptions): Promise<OpenDialogResult>;
    openPath(path: string): Promise<void>;

    windowHide(): Promise<void>;
    windowIsVisible(): Promise<boolean>;
    windowIsMinimized(): Promise<boolean>;
    windowOnFocusChanged(handler: (focused: boolean) => void): Promise<Unlisten>;
    windowOnResized(handler: () => void): Promise<Unlisten>;
}
