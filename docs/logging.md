# Logging & Debug (UI vs file)

Questo documento descrive come qaptar gestisce i messaggi verso la GUI e come (opzionalmente) scrive un log di debug su file, utile per diagnosticare cattura e trascrizione.

## Obiettivi

- **UI pulita**: mostrare solo messaggi importanti (start/stop/waiting/error), non dettagli tecnici (HRESULT, PID, retry, formati).
- **Debug riproducibile**: quando serve, ottenere breadcrumbs dettagliati in un file accanto al WAV, per capire *esattamente* dove/come fallisce una sessione.
- **SRP/layering**: la diagnostica del core funziona anche dalla sonda nativa.

## Due canali separati

### 1) UI log (user-facing)

- Scopo: feedback chiaro per l’utente, in italiano.
- Dove appare: pannello **Log** della GUI, una lista per workspace.
- Dove vive nel codice:
  - vista dei log: `logs` in [app/view.rs](../src-rune/src/app/view.rs)
  - storage in memoria: `RecordingService` / `TranscriptionService` (`core/src/<modulo>/application/service/mod.rs`), lista di `LogEntry` ([logging.rs](../core/src/shared/kernel/logging.rs)) limitata a `MAX_UI_LOG_ENTRIES`
  - testi: la shell li scrive dagli eventi tipizzati del core (`messages.rs` di ciascun modulo)
- Nota: questi messaggi sono volutamente pochi e ad alto livello.

### 2) DebugLog su file (opt-in)

- Scopo: diagnosi tecnica (WASAPI, activation, per-app PID resolve, ecc.).
- Dove viene scritto: **stesso path del WAV**, con estensione `.log` (es: `.../qaptar-xyz.wav` → `.../qaptar-xyz.log`).
- Toggle: runtime-only (non persistito in config), attivabile in **Log → Attiva file di log**.
- Sessione: ogni modulo ha il proprio `DEBUG_LOG` (`recording::application` e `transcription::application`). `RecordingService` apre la sessione quando sceglie il path del WAV, `TranscriptionService` quando il job lo carica, e ciascuno la chiude a fine job. Il file si apre in append: una trascrizione aggiunge le sue righe al log della registrazione dello stesso WAV.
- Sovrapposizioni: registrazione e trascrizione possono girare insieme, ciascuna nel file del proprio WAV. Ogni riga va nel log del modulo che la scrive.
- Attivato a metà di un job, il log apre subito il file di ogni sessione in corso; la sessione ricorda il suo WAV anche a log spento.
- Dove vive nel codice:
  - writer del file: [debug_log.rs](../core/src/shared/kernel/diagnostic/debug_log.rs)
- I messaggi sono in inglese.

## Formato del DebugLog

Il DebugLog usa una riga per evento, in formato **key=value** con valori sempre quotati/escaped quando necessario.

Esempio:

`ts_ms=1769164034352 level=info component="session" msg="start" wav_path="C:\\Users\\...\\file.wav" app_version="0.1.0"`

Campi tipici:

- `ts_ms`: timestamp Unix in millisecondi.
- `level`: `debug|info|warn|error`.
- `component`: area logica (es. `session`, `recording_start`, `per_app`, `activation`, `wasapi`).
- `msg`: evento/messaggio.
- Fields addizionali (variabili): `pid`, `timeout_ms`, `render_device_id`, `error`, ecc.

## Diagnostica sync e mix del microfono (Windows)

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
  - include `reason`, `matched_pid` ed `error` quando il gate cambia stato. `reason` è `activity_detected`, `no_active_capture_sessions`, `check_failed` (controllo delle sessioni fallito, con il motivo in `error`) o `check_timed_out` (nessun controllo concluso da 2 s); negli ultimi due casi il gate si apre, per non perdere la voce dell’utente.

Questi eventi sono emessi su transizioni stato (non in loop ad alta frequenza), quindi l’impatto prestazionale è trascurabile.

### Ciclo di vita della sessione

Ogni sessione si apre con `component=session msg="start"`, con `wav_path` e `app_version`, e si chiude con `msg="finished"` e il campo `outcome`.

Registrazione:

- `msg="config"` con i dettagli (job_id, out_dir, label, filestamp, profile, mic_mode, wait_for_audio, render_device_id, target e, per un’app, selector_type e selector_value)
- `msg="capture started"`, quando la cattura parte (per un’app, dopo l’attesa del suo audio)
- `component=startup_probe`, una riga per ogni formato rilevato all’avvio, letto solo se il log è già attivo; se la cattura fallisce subito può comparire dopo la riga di chiusura
- `msg="stop requested"`
- in chiusura: `finished` con `outcome="saved"`, `outcome="stopped_before_capture"` (fermata prima che la cattura partisse, senza WAV) o `outcome="error"` ed `error`; oppure `force stopped` o `stop timed out` con `partial_wav`

Trascrizione:

- `component=transcription`, una riga per ogni `TranscriptionEvent`, nel testo inglese del suo `Display`
- `component=transcribe.cpp`, i messaggi della libreria nativa e di ggml (caricamento del modello, dispositivi, errori), inoltrati dal [log bridge](../core/src/transcription/infrastructure/transcribe_cpp_engine/log_bridge.rs); senza il file di log non vanno da nessuna parte
- in chiusura: `finished` con `outcome` `completed`, `cancelled` o `error`

## Console e file

Ogni momento che la console mostra in italiano, il core lo scrive nel file in inglese (sezione precedente). La regola è **one-way**: il file può contenere più dettaglio della console, ma non il contrario. Un evento scritto con `DEBUG_LOG.event(...)` va solo nel file.

## Crash log (panic hook)

Separatamente dal DebugLog, qaptar installa un panic hook per scrivere un **crash report** (solo in caso di panic Rust).

- Dove vive: [crash_log.rs](../core/src/shared/kernel/diagnostic/crash_log.rs)
- Output: file `qaptar-crash-<ts_ms>.log`
- Destinazione: nella directory di configurazione del profilo e (se disponibile) anche nella output dir selezionata dall’utente.

Nota: questo non è un “Windows minidump”. È un report testuale con backtrace Rust (utile per panic, non per crash nativi/heap corruption).

## Performance / I/O policy

- DebugLog è **disabilitato di default**.
- Quando è abilitato, scrive ogni riga direttamente sul file, senza buffer, per minimizzare perdita di informazioni in caso di crash.
- Impatto: trascurabile rispetto al valore diagnostico, e non esiste quando il toggle è Off.

## Sonda nativa macOS: `record_probe`

Oltre ai log, per la diagnosi su macOS esiste una sonda eseguibile ([record_probe.rs](../core/examples/record_probe.rs)) che esercita il **percorso di registrazione del servizio**, dal selettore dell’app alla chiusura del WAV senza avviare l'app né la UI:

```sh
cargo run --locked -p qaptar-core --example record_probe                # registra 3 secondi in $TMPDIR
STOP_MS=10000 cargo run --locked -p qaptar-core --example record_probe    # durata personalizzata (ms)
LIST_APPS=playing cargo run --locked -p qaptar-core --example record_probe # app con audio attivo
LIST_APPS=all cargo run --locked -p qaptar-core --example record_probe     # tutte le app disponibili
APP="Google Chrome" cargo run --locked -p qaptar-core --example record_probe
APP="Google Chrome" MIC=auto DEBUG_LOG=1 STOP_MS=10000 cargo run --locked -p qaptar-core --example record_probe
MIC=on cargo run --locked -p qaptar-core --example record_probe           # cattura anche il microfono
SESSIONS=8 cargo run --locked -p qaptar-core --example record_probe       # sessioni consecutive (stana le race)
```

Va eseguita **con dell'audio in riproduzione**. Usare in `APP` il nome esatto oppure il percorso completo dell’eseguibile mostrato da `LIST_APPS=all`. Se il nome corrisponde a più app, la sonda si ferma prima della registrazione e richiede il percorso. Con `MIC=auto` il microfono segue l’app. `STOP_MS` comprende l’attesa. La sonda stampa l’esito e, se il WAV è stato salvato, il percorso e la dimensione.

La sonda mantiene attivi i misuratori di livello come l’app. Questo ha permesso di riprodurre, con `MIC=on` e sessioni ripetute, il blocco di Core Audio in `HALB_IOThread::_WaitForState` quando il microfono partiva dopo l’aggregato del tap.

Con `DEBUG_LOG=1` il file di log accanto al WAV riporta `resolved_pid` quando il servizio individua il processo da registrare. La conferma che i flussi sono partiti è `capture started`. Seguono `tap_updated` quando cambiano i processi audio e `app_exited` quando l’app si chiude. In modo Auto, `mic_gate_state_changed` indica quando il mixer include o esclude il microfono. Il flusso del microfono rimane aperto durante la registrazione. Il segnale dipende dall’uso di un ingresso da parte dell’app, che può restare attivo anche quando il pulsante della chiamata indica «Muto».

### A cosa serve

1. **Separare UI da nativo**: se un bug di registrazione si manifesta in app, la sonda risponde alla domanda "è la UI o è il layer nativo?". WAV buono dalla sonda ⇒ problema nel collegamento tra UI Rune e core; silenzio o errore ⇒ problema nativo o di permessi.
2. **Diagnosticare il permesso TCC (trappola nota)**: senza il permesso *System Audio Recording* (`kTCCServiceAudioCapture`), CoreAudio **non fallisce**: il tap consegna callback regolari con campioni tutti a zero. Il sintomo è un WAV di dimensione corretta ma di puro silenzio.

### La trappola dei run dev da terminale

Nei run da terminale (`cargo run`, la sonda stessa) il processo responsabile per TCC è **l'app terminale**, non qaptar. Se il terminale non ha `NSAudioCaptureUsageDescription` nel proprio Info.plist (nessun terminale comune ce l'ha), `tccd` rifiuta **senza mostrare alcun prompt**. Il permesso va concesso a mano: Impostazioni di Sistema → Privacy e Sicurezza → Registrazione schermo e audio di sistema → sezione "Solo registrazione audio di sistema" → "+" → aggiungere l'app terminale.

L'app bundled non ha questo problema: `src-rune/macos/Info.plist` contiene la chiave e macOS può chiedere il permesso alla prima cattura.

### Interpretazione rapida

| Esito sonda | Diagnosi |
| --- | --- |
| WAV con audio reale | nativo OK; se l'app fallisce, guardare la shell e il suo collegamento al core |
| WAV di solo silenzio (dimensione corretta) | permesso TCC mancante per il processo responsabile |
| `Err(... produced no audio frames ...)` | il tap non consegna callback (device/aggregate); nessun file residuo su disco |
| sonda che non termina (il WAV resta della sola intestazione, 80 byte) | thread appeso all'avvio degli stream (deadlock HAL); campionare con `sample <pid>` |

## Sonda di trascrizione: `transcribe_probe`

[transcribe_probe.rs](../core/examples/transcribe_probe.rs) trascrive un WAV con il vero `TranscriptionService` (catalogo, cache Hugging Face, chunk, unione, motore transcribe.cpp) senza avviare l'app, in un profilo temporaneo che poi cancella. Scarica il modello e il rilevatore del parlato se mancano.

```sh
cargo run --locked --release -p qaptar-core --example transcribe_probe -- riunione.wav testo.txt     # Cohere in italiano
MODEL=nano cargo run --locked --release -p qaptar-core --example transcribe_probe -- riunione.wav testo.txt         # Cohere nano
LANGUAGE=en cargo run --locked --release -p qaptar-core --example transcribe_probe -- riunione.wav testo.txt
CHUNKS=1 cargo run --locked --release -p qaptar-core --example transcribe_probe -- riunione.wav testo.txt
SPEAKER_LINES=1 cargo run --locked --release -p qaptar-core --example transcribe_probe -- riunione.wav testo.txt
```

Stampa il dispositivo su cui calcola il modello, il tempo, le parole, i chunk saltati perché senza parlato e gli avvisi del motore, e scrive il testo finale nel secondo argomento. Con `CHUNKS=1` stampa anche il testo di ogni chunk, per distinguere un errore di trascrizione da uno di unione. Con `SPEAKER_LINES=1` va a capo quando cambia chi parla, come la spunta delle impostazioni: scarica anche il riconoscitore dei parlanti e stampa quando comincia a cercarli e quanti ne ha trovati.
