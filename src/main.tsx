import React from 'react';
import ReactDOM from 'react-dom/client';
import './index.css';
import App from './app/App';
import { getDevFixtureKey } from './dev/dev-mode';

async function bootstrap() {
    const isDevMode = getDevFixtureKey(window.location.search) !== null;

    let RootNode: React.ReactElement;
    if (isDevMode) {
        const { DevModePage } = await import('./dev');
        RootNode = <DevModePage />;
    } else {
        RootNode = <App />;
    }

    ReactDOM.createRoot(document.getElementById('root') as HTMLElement).render(
        <React.StrictMode>{RootNode}</React.StrictMode>,
    );
}

void bootstrap();
