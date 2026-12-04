# Architettura

Qaptar è un’app desktop Rune che usa il crate Rust `qaptar-core` per registrare audio e trascrivere WAV con Parakeet ONNX. Windows è la piattaforma principale: lì si registra il mix di sistema o una singola app; su macOS solo il mix di sistema.

Questo documento descrive i moduli, la direzione delle dipendenze e i flussi principali. Gli errori sono in [error_handling.md](./error_handling.md), log e diagnostica in [logging.md](./logging.md).

## Struttura

Il workspace Cargo contiene [il core](../core/Cargo.toml) e [la shell Rune](../src-rune/Cargo.toml). Entrambi sono divisi per capability: `recording` e `transcription`.

```text
core/src/
├── shared/           usato da entrambi i moduli
│   ├── kernel/       AppError, log in memoria, debug log, crash log
│   ├── audio/        formato audio e DSP (mixer, resampler, quantizzazione)
│   ├── wav/          writer, reader e riparazione dei WAV
│   └── preferences/  config.json diviso in sezioni (PreferenceSection)
├── recording/
│   ├── domain/       regole pure: profili, modi del microfono, target di cattura, errori tipizzati
│   ├── application/  servizi e port: RecordingService, SystemQueryService, DiagnosticsService, WavToolsService
│   └── infrastructure/
│       ├── windows/  WASAPI: mix di sistema, cattura per app, gating del microfono
│       ├── macos/    CoreAudio process tap, solo mix di sistema
│       ├── pipeline/ conversione verso il profilo e scrittura del WAV
│       └── unsupported.rs
├── transcription/
│   ├── domain/       piano dei chunk, stato dei run, scelta della precisione, errori ed eventi tipizzati
│   ├── application/  TranscriptionService, run, preferenze, decodifica del WAV
│   └── infrastructure/  ORT Parakeet TDT, cache Hugging Face, run store su disco, rilevamento hardware
└── wiring.rs         compone i servizi e sceglie la piattaforma

src-rune/src/
├── main.rs           avvio, tray, uscita
├── app/              State con le due schermate, layout, pannello log, manutenzione
├── ui/               widget, Confirmation, UiHost, testi degli errori comuni
├── recording/        schermata, handler e viste della registrazione
└── transcription/    schermata, handler e viste della trascrizione
```

## Regole di dipendenza

La direzione è unica: nel core `shared` → `recording` → `transcription` → `wiring`, nella shell `ui` → `recording` → `transcription` → `app`. Un modulo non nomina quelli che vengono dopo.

- **Layer**: in ogni modulo del core `domain` e `application` non nominano `infrastructure`. L’`application` definisce i port (`application/ports/`), l’`infrastructure` li implementa.
- **Piattaforma**: i `#[cfg]` di piattaforma stanno solo in `infrastructure/` e in [`wiring.rs`](../core/src/wiring.rs), che sceglie quale `recording_ports()` usare. Un adapter che manca su una piattaforma restituisce `AppError::UnsupportedPlatform`.
- **Capacità**: la shell non sceglie la piattaforma. `RecordingService::capabilities()` dice se si può registrare una singola app e scegliere il dispositivo di uscita, e la shell mostra i controlli di conseguenza.
- **Regole nel core**: ciclo di vita dei job, timeout di stop, validazione degli input e gestione dei checkpoint stanno nei servizi del core, così non vanno riscritte quando cambia la shell.
- **Host nella shell**: handler e viste di un modulo sono generici sullo stato dell’app e lo raggiungono solo tramite il proprio host (`RecordingHost`, `TranscriptionHost`, entrambi estensioni di `UiHost`). `app/state.rs` li implementa.

Le regole sono verificate da [`core/tests/module_boundaries.rs`](../core/tests/module_boundaries.rs) e [`src-rune/tests/module_boundaries.rs`](../src-rune/tests/module_boundaries.rs), eseguiti da `cargo test --locked`.

## Profilo e persistenza

La shell risolve la directory di configurazione di `com.andrea.qaptar`, o `QAPTAR_PROFILE_DIR` se impostata. Ogni modulo legge e scrive la propria sezione di `config.json` tramite `PreferencesStore`. I run di trascrizione stanno nella directory `transcriptions/` e si ritrovano da un hash del percorso canonico del WAV (`compute_run_state_path`).

## Flussi principali

### Registrazione

1. La shell chiede a `RecordingService` il modo di cattura: l’app scelta o il mix di sistema. Una registrazione di un’app salvata diventa mix di sistema dove la piattaforma non registra le app.
2. Il servizio risolve il target tramite i port dei processi e delle sessioni audio, sceglie il microfono effettivo e, per un’app, aspetta che l’app produca audio prima di avviare la cattura.
3. L’adapter della piattaforma cattura render e microfono, mixa in f32 e passa i campioni alla pipeline, che converte verso il profilo e scrive il WAV in streaming.
4. Lo stop chiude il WAV; se non termina entro il timeout, il servizio forza l’arresto e segnala il WAV parziale.

Per i profili PCM16 la quantizzazione applica un soft limiter conservativo e il dither TPDF ([quantize.rs](../core/src/shared/audio/dsp/quantize.rs)). Il path Windows con microfono è descritto in [recording_event_sync.md](./recording_event_sync.md).

### Trascrizione

1. L’utente sceglie un WAV; se ha già un run, `TranscriptionService` lo riapre invece di avviarne uno nuovo.
2. Il servizio decodifica il WAV in mono 16 kHz tramite `WavSourcePort`.
3. Pianifica i chunk (lunghezza e overlap) e salva lo stato del run tramite `RunStorePort`.
4. Sceglie la precisione Parakeet con `resolve_parakeet_choice` e le capacità di `HardwareProbePort`.
5. Risolve il modello tramite `ModelResolverPort`, con il progresso del download.
6. Trascrive un chunk alla volta con `TranscriptionEnginePort`, aggiornando lo stato del run.
7. A run completo scrive il `.txt` finale.

Gli eventi del job arrivano alla shell come `TranscriptionEvent`. C’è una sola trascrizione attiva alla volta, e un run interrotto si riprende dal suo stato.

## Modelli

I modelli non stanno nel repository: `HfHubModelResolver` li scarica nella cache Hugging Face, configurabile con le variabili d’ambiente di `hf-hub`. L’execution provider è DirectML su Windows, con fallback CPU se non si inizializza; CPU altrove.

## Riferimenti

- Specifica prodotto: [PRODUCT.md](../PRODUCT.md)
- Errori: [error_handling.md](./error_handling.md)
- Log e diagnostica: [logging.md](./logging.md)
