# Logging & Debug (UI vs file)

Questo documento descrive come qaptar gestisce i messaggi verso la GUI e come (opzionalmente) scrive un log di debug su file, utile per diagnosticare cattura e trascrizione.

## Obiettivi

- **UI pulita**: mostrare solo messaggi importanti (start/stop/waiting/error), non dettagli tecnici (HRESULT, PID, retry, formati).
- **Debug riproducibile**: quando serve, ottenere breadcrumbs dettagliati in un file accanto al WAV, per capire *esattamente* dove/come fallisce una sessione.
- **SRP/layering**: la diagnostica del core funziona anche dalla sonda nativa.

## Due canali separati

### 1) UI log (user-facing)

- Scopo: feedback chiaro per l’utente.
- Dove appare: “console” della GUI.
- Dove vive nel codice:
  - vista dei log: `src-rune/src/view.rs`
  - storage in memoria: `RecordingService` / `TranscriptionService` (`core/src/features/*/service/`, lista `LogEntry`)
- Nota: questi messaggi sono volutamente pochi e ad alto livello.

### 2) DebugLog su file (opt-in)

- Scopo: diagnosi tecnica (WASAPI, activation, per-app PID resolve, ecc.).
- Dove viene scritto: **stesso path del WAV**, con estensione `.log` (es: `.../qaptar-xyz.wav` → `.../qaptar-xyz.log`).
- Toggle: runtime-only (non persistito in config), attivabile in **Mostra log → Attiva file di log**.
- Dove vive nel codice:
  - writer del file: `core/src/shared/diagnostic/debug_log.rs`

## Formato del DebugLog

Il DebugLog usa una riga per evento, in formato **key=value** con valori sempre quotati/escaped quando necessario.

Esempio:

`ts_ms=1769164034352 level=info component="ui" msg="Recording started" path="C:\\Users\\...\\file.wav"`

Campi tipici:

- `ts_ms`: timestamp Unix in millisecondi.
- `level`: `debug|info|warn|error`.
- `component`: area logica (es. `session`, `per_app`, `activation`, `wasapi`, `ui`).
- `msg`: evento/messaggio.
- Fields addizionali (variabili): `pid`, `timeout_ms`, `render_device_id`, `error`, ecc.

## Diagnostica sync/mix (event-driven)

Nel path recording con microfono (`with_mic`) sono presenti eventi specifici per la diagnosi della sincronizzazione mic/render:

- `component=wasapi msg="mic_sync_offset_established"`
  - offset iniziale tra timeline mic e render (in samples).
- `component=wasapi msg="mic_sync_autotune"`
  - segnala quando l’auto-healing ritocca i parametri (tolleranza jitter / offset correction).
- `component=wasapi msg="mic_mix_diagnostics"`
  - KPI aggregati a finestra (tipicamente 2s), tra cui:
    - `underflow_samples`
    - `concealed_samples`
    - `sync_late_drop_samples`
    - `sync_gap_samples`
    - `sync_jitter_absorbed_samples`
    - `sync_jitter_tolerance_samples`
    - `sync_target_queue_samples`
    - `sync_offset_samples`

Interpretazione rapida:
- sessione stabile: `underflow_samples`, `sync_gap_samples`, `sync_late_drop_samples` vicini a 0;
- durante assestamento iniziale/variazioni di carico, possono crescere temporaneamente.

## Diagnostica mic gate (auto)

Per `mic_mode=auto`:

- `component=per_app msg="mic_gate_candidates"`
  - include dimensione set candidati e strategia di matching process tree.
- `component=wasapi msg="mic_gate_state_changed"`
  - include `reason` e `matched_pid` quando il gate cambia stato.

Questi eventi sono emessi su transizioni stato (non in loop ad alta frequenza), quindi l’impatto prestazionale è trascurabile.

### Header e “session config”

All’inizio di una sessione (quando viene determinato il path del WAV) vengono scritti:

- `component=session msg="start"` con `wav_path` e `app_version`
- `component=session msg="config"` con dettagli utili (target, profile, mic_mode, wait_for_audio, render_device_id, out_dir, filestamp, job_id)

## Mirror UI → DebugLog (quando abilitato)

Quando il DebugLog è attivo, ogni entry “importante” inviata alla UI viene anche riportata nel file con:

- `component=ui`
- `ts_ms` uguale a quello della UI (per correlazione precisa)
- eventuale `path=...` se presente

Questo mantiene la GUI pulita, ma consente di ricostruire una timeline completa nel `.log`.

## Regola di inoltro (direzione unica)

Per evitare ambiguità, la regola è intenzionalmente **one-way**:

- un messaggio UI (`append_and_emit_log`) viene mostrato in GUI e, se debug è ON, viene anche scritto nel file `.log`;
- un evento scritto direttamente con `debug_log::event(...)` è **debug-only** e non viene aggiunto alla console UI.

In pratica: il file debug può contenere più dettaglio della UI, ma non il contrario.

### Caso trascrizione: warning KV cache

Durante la trascrizione, i warning tecnici della KV cache seguono questa policy:

- in UI: un warning sintetico una sola volta per job;
- in debug log (se ON): dettagli tecnici completi (fallback, motivo, eventuali input opzionali ignorati).

Obiettivo: UI leggibile per l’utente, dettaglio completo disponibile nel `.log` per diagnosi.

## Crash log (panic hook)

Separatamente dal DebugLog, qaptar installa un panic hook per scrivere un **crash report** (solo in caso di panic Rust).

- Dove vive: `core/src/shared/diagnostic/crash_log.rs`
- Output: file `qaptar-crash-<ts_ms>.log`
- Destinazione: nella directory di configurazione del profilo e (se disponibile) anche nella output dir selezionata dall’utente.

Nota: questo non è un “Windows minidump”. È un report testuale con backtrace Rust (utile per panic, non per crash nativi/heap corruption).

## Performance / I/O policy

- DebugLog è **disabilitato di default**.
- Quando è abilitato, fa `flush()` ad ogni riga per minimizzare perdita di informazioni in caso di crash.
- Impatto: trascurabile rispetto al valore diagnostico, e non esiste quando il toggle è Off.

## Sonda nativa macOS: `record_probe`

Oltre ai log, per la diagnosi su macOS esiste una sonda eseguibile che esercita il **vero percorso di registrazione system mix** (`MacRecorder::record_to_wav`) senza avviare l'app né la UI:

```sh
cargo run --locked -p qaptar-core --example record_probe                # registra 3 secondi in $TMPDIR
STOP_MS=10000 cargo run --locked -p qaptar-core --example record_probe    # durata personalizzata (ms)
MIC=on cargo run --locked -p qaptar-core --example record_probe           # cattura anche il microfono
SESSIONS=8 cargo run --locked -p qaptar-core --example record_probe       # sessioni consecutive (stana le race)
```

Va eseguita **con dell'audio in riproduzione**. Stampa il `Result` della registrazione e il path/dimensione del WAV prodotto. Gira in condizioni simili all'app (level meter attivi con callback) per intercettare anche bug che non si manifestano in condizioni minimali — ad es. il deadlock CoreAudio all'avvio del mic (`AudioOutputUnitStart` bloccato in `HALB_IOThread::_WaitForState` se il mic parte dopo l'aggregate del tap), riprodotto solo con `MIC=on` su sessioni ripetute.

### A cosa serve

1. **Separare UI da nativo**: se un bug di registrazione si manifesta in app, la sonda risponde alla domanda "è la UI o è il layer nativo?". WAV buono dalla sonda ⇒ problema nel collegamento tra UI Rune e core; silenzio o errore ⇒ problema nativo o di permessi.
2. **Diagnosticare il permesso TCC (trappola nota)**: senza il permesso *System Audio Recording* (`kTCCServiceAudioCapture`), CoreAudio **non fallisce**: il tap consegna callback regolari con campioni tutti a zero. Il sintomo è un WAV di dimensione corretta ma di puro silenzio.

### La trappola dei run dev da terminale

Nei run da terminale (`cargo run`, la sonda stessa) il processo responsabile per TCC è **l'app terminale**, non qaptar. Se il terminale non ha `NSAudioCaptureUsageDescription` nel proprio Info.plist (nessun terminale comune ce l'ha), `tccd` rifiuta **senza mostrare alcun prompt**. Il permesso va concesso a mano: Impostazioni di Sistema → Privacy e Sicurezza → Registrazione schermo e audio di sistema → sezione "Solo registrazione audio di sistema" → "+" → aggiungere l'app terminale.

L'app bundled non ha questo problema: `src-rune/macos/Info.plist` contiene la chiave e macOS può chiedere il permesso alla prima cattura.

### Interpretazione rapida

| Esito sonda | Diagnosi |
| --- | --- |
| WAV con audio reale | nativo OK; se l'app fallisce, guardare UI/comandi |
| WAV di solo silenzio (dimensione corretta) | permesso TCC mancante per il processo responsabile |
| `Err(... produced no audio frames ...)` | il tap non consegna callback (device/aggregate); nessun file residuo su disco |
| sonda che non termina (WAV resta a 40 byte) | thread appeso all'avvio degli stream (deadlock HAL); campionare con `sample <pid>` |
