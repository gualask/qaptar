import { IconRefresh, IconRotate } from '@tabler/icons-react';
import { Component, type ErrorInfo, type PropsWithChildren } from 'react';

import { Button } from './Button';
import { Panel } from './Panel';

export class ErrorBoundary extends Component<
    PropsWithChildren<{ title?: string }>,
    { error: Error | null }
> {
    state: { error: Error | null } = { error: null };

    static getDerivedStateFromError(error: Error) {
        return { error };
    }

    componentDidCatch(_error: Error, _errorInfo: ErrorInfo) {}

    render() {
        if (!this.state.error) return this.props.children;

        return (
            <div className="h-full p-6 bg-slate-950 text-slate-100">
                <Panel className="p-6 max-w-2xl">
                    <div className="text-lg font-bold">{this.props.title ?? 'UI crashed'}</div>
                    <div className="mt-2 text-sm text-slate-300">
                        {String(this.state.error.message || this.state.error)}
                    </div>
                    <pre className="mt-4 text-xs text-slate-400 whitespace-pre-wrap font-mono max-h-64 overflow-auto">
                        {this.state.error.stack}
                    </pre>
                    <div className="mt-4 flex gap-2">
                        <Button
                            type="button"
                            variant="secondary"
                            size="sm"
                            onClick={() => this.setState({ error: null })}
                        >
                            <IconRotate className="h-4 w-4" />
                            Try to recover
                        </Button>
                        <Button
                            type="button"
                            variant="secondary"
                            size="sm"
                            onClick={() => window.location.reload()}
                        >
                            <IconRefresh className="h-4 w-4" />
                            Reload
                        </Button>
                    </div>
                </Panel>
            </div>
        );
    }
}
