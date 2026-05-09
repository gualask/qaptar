import App from '@/app/App';
import { setBridge } from '@/infra/bridge';

import { browserBridge } from './browser-bridge';
import { DevModeShell } from './DevModeShell';
import {
    DEV_FIXTURE_INDEX_KEY,
    DEV_RUNTIME_APP_KEY,
    getDevFixtureHref,
    getDevFixtureKey,
} from './dev-mode';

const FIXTURE_KEYS = [DEV_RUNTIME_APP_KEY] as const;

function DevIndexPage() {
    return (
        <div className="min-h-screen bg-slate-950 px-6 py-10 text-slate-100">
            <div className="mx-auto flex w-full max-w-3xl flex-col gap-6">
                <div className="space-y-2">
                    <p className="text-xs font-bold uppercase tracking-[0.2em] text-emerald-400">
                        Dev Fixtures
                    </p>
                    <h1 className="text-3xl font-semibold">Qaptar fixture index</h1>
                    <p className="max-w-2xl text-sm leading-6 text-slate-400">
                        Pagine browser-only per ispezione DOM, debug layout e run Playwright senza
                        runtime Tauri. Il browser bridge intercetta tutte le invoke con dati mock.
                    </p>
                </div>

                <div className="rounded-2xl border border-slate-800 bg-slate-900/50 p-5 shadow-sm">
                    <ul className="space-y-3">
                        {FIXTURE_KEYS.map((key) => (
                            <li key={key}>
                                <a
                                    href={getDevFixtureHref(key)}
                                    className="inline-flex rounded-lg bg-emerald-500/10 px-3 py-2 text-sm font-medium text-emerald-300 transition-colors hover:bg-emerald-500/20"
                                >
                                    {key}
                                </a>
                            </li>
                        ))}
                    </ul>
                </div>
            </div>
        </div>
    );
}

function UnknownFixturePage({ fixtureKey }: { fixtureKey: string }) {
    return (
        <div className="min-h-screen bg-slate-950 px-6 py-10 text-slate-100">
            <div className="mx-auto flex w-full max-w-2xl flex-col gap-5 rounded-2xl border border-slate-800 bg-slate-900/50 p-6 shadow-sm">
                <div className="space-y-2">
                    <p className="text-xs font-bold uppercase tracking-[0.2em] text-emerald-400">
                        Dev Fixtures
                    </p>
                    <h1 className="text-2xl font-semibold">Fixture sconosciuta</h1>
                    <p className="text-sm text-slate-400">
                        Nessuna fixture registrata per <code>{fixtureKey}</code>.
                    </p>
                </div>
                <a
                    href={getDevFixtureHref(DEV_FIXTURE_INDEX_KEY)}
                    className="inline-flex w-fit rounded-lg bg-slate-800 px-3 py-2 text-sm font-medium text-slate-100 hover:bg-slate-700"
                >
                    Torna all'indice
                </a>
            </div>
        </div>
    );
}

function selectFixture(fixtureKey: string | null) {
    if (!fixtureKey || fixtureKey === DEV_FIXTURE_INDEX_KEY) {
        return <DevIndexPage />;
    }

    if (fixtureKey === DEV_RUNTIME_APP_KEY) {
        return <App />;
    }

    return <UnknownFixturePage fixtureKey={fixtureKey} />;
}

export function DevModePage() {
    setBridge(browserBridge);

    const fixtureKey = getDevFixtureKey(window.location.search);

    return <DevModeShell>{selectFixture(fixtureKey)}</DevModeShell>;
}
