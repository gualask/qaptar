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
│   ├── wav/          writer e reader dei WAV; il reader legge anche un WAV rimasto non finalizzato
│   └── preferences/  config.json diviso in sezioni (PreferenceSection)
├── recording/
│   ├── domain/       regole pure: profili, modi del microfono, target di cattura, errori tipizzati
│   ├── application/  servizi e port: RecordingService, SystemQueryService, DiagnosticsService
│   └── infrastructure/
│       ├── windows/  WASAPI: mix di sistema, cattura per app, gating del microfono
│       ├── macos/    CoreAudio process tap, solo mix di sistema
│       ├── pipeline/ conversione verso il profilo e scrittura del WAV
│       └── unsupported.rs
├── transcription/
│   ├── domain/       piano dei chunk, stato dei run, filtri dei blocchi, catalogo del modello, scelta della variante, errori ed eventi tipizzati
│   ├── application/  TranscriptionService, run, varianti del modello, preferenze, decodifica del WAV
│   └── infrastructure/  ORT (una cartella per modello: parakeet_tdt/), cache Hugging Face, ricerca dei file del modello, run store su disco, rilevamento hardware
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

La shell risolve la directory di configurazione di `com.andrea.qaptar`, o `QAPTAR_PROFILE_DIR` se impostata. Ogni modulo legge e scrive la propria sezione di `config.json` tramite `PreferencesStore`. I run di trascrizione stanno nella directory `transcriptions/` e si ritrovano da un hash del percorso canonico del WAV (`compute_run_state_path`). Le opzioni dei run nei checkpoint e le impostazioni di trascrizione in `config.json` passano da un tipo che ne fissa il formato salvato ([stored_options.rs](../core/src/transcription/domain/stored_options.rs), `StoredDefaults` in [preferences.rs](../core/src/transcription/application/preferences.rs)): lì i filtri dei blocchi restano sotto `parakeet_tdt`, come prima che valessero per ogni modello.

## Flussi principali

### Registrazione

1. La shell chiede a `RecordingService` il modo di cattura: l’app scelta o il mix di sistema. Una registrazione di un’app salvata diventa mix di sistema dove la piattaforma non registra le app.
2. Il servizio risolve il target tramite i port dei processi e delle sessioni audio, sceglie il microfono effettivo e, per un’app, aspetta che l’app produca audio prima di avviare la cattura.
3. L’adapter della piattaforma cattura render e microfono, mixa in f32 e passa i campioni alla pipeline, che converte verso il profilo e scrive il WAV in streaming.
4. Lo stop chiude il WAV; se non termina entro il timeout, il servizio forza l’arresto e segnala il WAV parziale.

Per i profili PCM16 la quantizzazione applica un soft limiter conservativo e il dither TPDF ([quantize.rs](../core/src/shared/audio/dsp/quantize.rs)). Il path Windows con microfono è descritto in [recording_event_sync.md](./recording_event_sync.md).

### Trascrizione

1. L’utente sceglie un WAV; se ha già un run, `TranscriptionService` lo riapre invece di avviarne uno nuovo.
2. Prima di avviare, riprendere o rifare un blocco, il servizio controlla che la variante del modello del run sia sul computer (vedi [Modelli](#modelli)). Se manca e la richiesta non consente il download, non avvia nulla e risponde `ModelError::Missing`; la shell chiede se scaricarla o cercarla in una cartella.
3. Il servizio decodifica il WAV in mono 16 kHz tramite `WavSourcePort`.
4. Pianifica i chunk (lunghezza e overlap) e salva lo stato del run tramite `RunStorePort`.
5. Trova i file del modello, o li scarica se consentito, con il progresso del download.
6. Trascrive un chunk alla volta con `TranscriptionEnginePort`, aggiornando lo stato del run. I filtri del run valgono per ogni modello e li applica il servizio: un chunk sotto le soglie di livello non arriva al modello, e un testo di sola punteggiatura su almeno 3 s viene scartato.
7. A run completo scrive il `.txt` finale.

Gli eventi del job arrivano alla shell come `TranscriptionEvent`. C’è un solo job alla volta (trascrizione, download del modello o ricerca in una cartella), e un run interrotto si riprende dal suo stato.

## Modelli

I modelli non stanno nel repository. Il catalogo ([model_catalog.rs](../core/src/transcription/domain/model_catalog.rs)) è l'unico elenco dei modelli supportati: un run è accettato se nomina il suo repository. Elenca le due varianti di Parakeet v3 a un commit fissato: Bilanciato (encoder INT8, circa 725 MB) e Qualità (encoder FP32, circa 2,5 GB). Per ogni file dà nome, dimensione e hash blake3.

- **Presenza.** Una variante è sul computer quando i suoi file stanno nei percorsi ricordati (chiave `transcription_models` di `config.json`, fuori dalle opzioni dei run e dai checkpoint) o nella cache Hugging Face (`HfHubModelStore`, `snapshots/<commit>/`, lo stesso formato di hf-hub e della libreria Python). Il controllo legge solo le dimensioni: niente hash e niente rete.
- **Scegli cartella.** Percorre la cartella con le sottocartelle, calcola il blake3 solo dei file con una dimensione del catalogo e ricorda le varianti complete, anche con file rinominati. Il file dei pesi FP32 deve chiamarsi `encoder-model.onnx.data` e stare accanto al suo encoder, che lo cita per nome.
- **Download.** Parte solo con il consenso dell'utente. Scarica nella cache i file mancanti, senza mai inviare token, riprende un download interrotto da `blobs/<etag>.incomplete` e confronta ogni file con il catalogo prima di metterlo nello snapshot. La cache si sposta con `HF_HUB_CACHE` o `HF_HOME`.
- **Variante dei run.** I nuovi run usano la variante scelta nella lista delle impostazioni, Bilanciato per default. Il vecchio valore `auto` delle impostazioni si legge come Bilanciato; un run salvato con `auto` riprende con la variante scelta allora dall'hardware.

Il preprocessore è l'eccezione: `nemo128.onnx` (140 KB), lo spettrogramma mel di NeMo esportato nello stesso repository allo stesso commit (licenza CC-BY-4.0), sta nel repository accanto a [audio.rs](../core/src/transcription/infrastructure/ort/parakeet_tdt/audio.rs) ed entra nell'eseguibile. Serve a entrambe le varianti e gira sempre su CPU.

L’execution provider dell'encoder è DirectML su Windows, con fallback CPU se non si inizializza; CPU altrove.

## Riferimenti

- Specifica prodotto: [PRODUCT.md](../PRODUCT.md)
- Errori: [error_handling.md](./error_handling.md)
- Log e diagnostica: [logging.md](./logging.md)
