# Dev browser mode (audit con Playwright)

Modalità che fa girare la UI in un browser puro (senza runtime Tauri) per
ispezione DOM, debug layout e audit automatici con Playwright. Tutte le
chiamate native (`invoke`, `listen`, `getCurrentWindow`, `openDialog`,
`openPath`) vengono intercettate da un **browser bridge** con dati mock.

## Avvio

```bash
pnpm dev
# poi apri http://localhost:1420/?dev=runtime-app
```

L'index delle fixtures è su `http://localhost:1420/?dev=fixtures`.

Se la query string non contiene `dev=`, l'app si avvia normalmente e si
aspetta il runtime Tauri (comportamento invariato per `pnpm tauri dev` /
build di produzione).

## Architettura

```
src/
├── infra/bridge/
│   ├── types.ts              # interfaccia TauriBridge
│   ├── tauri-bridge-real.ts  # delega a @tauri-apps/* (default)
│   └── index.ts              # export bridge + setBridge/getBridge
└── dev/
    ├── browser-bridge.ts     # impl browser con mock + emitter eventi
    ├── dev-mode.ts           # parsing query string ?dev=<key>
    └── index.tsx             # router + DevModePage
```

Il modulo `@/infra/bridge` espone un singleton `bridge` che inoltra a
un'implementazione attiva. Il default è `tauriBridgeReal`. In dev mode,
prima di montare l'app, `setBridge(browserBridge)` sostituisce
l'implementazione attiva.

**Regola**: nessun file fuori da `src/infra/bridge/` o `src/dev/` deve
importare direttamente da `@tauri-apps/*`. Tutti i hook e gli API client
passano per `bridge`. Vedi `src/shared/api/*.ts` per il pattern.

## Aggiungere un comando Tauri

1. Definisci il command lato Rust in `src-tauri/` ed elencalo in
   `src-tauri/permissions/default.toml` (vedi memoria progetto).
2. Aggiungi il wrapper TypeScript in `src/shared/api/<dominio>.ts`
   usando `bridge.invoke<T>('command_name', args)`.
3. Aggiungi un handler mock in `src/dev/browser-bridge.ts` dentro
   l'oggetto `commandHandlers`. Restituisci dati realistici per
   l'audit.

## Aggiungere un evento Tauri

1. Aggiungi la chiave in `src/shared/api/<dominio>.ts` come
   `*_EVENTS` const.
2. Consuma con `useTauriEvent(eventName, handler)` (passa già da
   `bridge.listen`).
3. Per emettere l'evento dal browser bridge usa
   `emitBridgeEvent(eventName, payload)` o helper dedicati come
   `setBrowserRecordingState(...)`.

## Aggiungere una fixture

Per ora c'è solo `runtime-app` (app intera con bridge browser). Per
fixture più granulari (es. modale isolata, stato di errore) aggiungi
in `src/dev/index.tsx`:

```tsx
const FIXTURE_KEYS = [DEV_RUNTIME_APP_KEY, 'recording-error'] as const;

if (fixtureKey === 'recording-error') {
    setBrowserRecordingState({ type: 'Error', message: 'Mock failure' });
    return <App />;
}
```

## Vincoli di dimensione

Il dev mode legge `width`/`height`/`minWidth`/`minHeight` da
`src-tauri/tauri.conf.json` (unica sorgente di verità:
`src/dev/window-constraints.ts` importa direttamente il JSON).

### Default — frame fisso a min size

`?dev=runtime-app` renderizza l'app dentro un frame fisso pari al
default Tauri (in qaptar `1100×720`, che coincide col minimo
supportato). Indipendentemente dalla dimensione della finestra
Chromium o della viewport Playwright, il body è bloccato a quelle
dimensioni e l'app non si espande oltre.

Questo è il default perché il **worst case supportato** è la
dimensione più informativa per cacciare bug di layout (testo che va
a capo, sovrapposizioni, dropdown che escono). A risoluzioni più
ampie i bug tipicamente spariscono e l'audit perde valore.

### Opt-in — viewport piena

`?dev=runtime-app&size=full` rilascia il frame fisso: l'app riempie
la viewport del browser. In questa modalità `<html>` ottiene
`min-width`/`min-height` pari al minimo Tauri e, se la viewport
scende sotto soglia, compare un banner ambra in alto. I bug a
viewport più piccola del minimo **non sono riproducibili in
produzione** (Tauri rifiuta il resize a livello OS) e vanno
ignorati.

Usa `size=full` quando vuoi audit a risoluzioni grandi (verificare
spaziatura/respiro su monitor 4K) o testare il banner.

## Limiti del browser bridge

- I level meter (`qaptar://level-meter`) non vengono emessi: i VU
  restano a zero. Aggiungere `setInterval` in `browserBridge` se serve
  per audit visivi.
- `windowOnFocusChanged` / `windowOnResized` sono no-op.
- `bridge.openDialog` restituisce path mock costanti
  (`/Users/dev/Recordings/sample.wav` per WAV, etc.).
- `bridge.openPath` logga in console invece di aprire path nativi.

## Audit con Playwright MCP

Con il server `playwright-mcp` configurato, da Claude Code puoi:

```
1. Avvia: pnpm dev (background)
2. Naviga: http://localhost:1420/?dev=runtime-app
3. browser_snapshot / browser_take_screenshot per ispezionare
4. browser_click / browser_evaluate per interagire e leggere il DOM
```

Le fixtures sono pensate per essere stabili (no race con backend),
così Playwright può ispezionare layout/a11y in modo deterministico.
