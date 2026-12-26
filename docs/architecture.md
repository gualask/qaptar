# Architettura

Qaptar è un’app desktop Rune che usa il crate Rust `qaptar-core` per registrare audio e trascrivere WAV con transcribe.cpp. Windows e macOS supportano il mix di sistema e la registrazione di una singola app.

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
│   ├── application/  servizi e port: RecordingService, SystemQueryService
│   └── infrastructure/
│       ├── windows/  WASAPI: mix di sistema, cattura per app, gating del microfono
│       ├── macos/    Core Audio process tap per il mix di sistema o una singola app
│       ├── pipeline/ conversione verso il profilo e scrittura del WAV
│       └── unsupported.rs
├── transcription/
│   ├── domain/       piano e unione dei chunk, stato dei run, filtro dei testi, catalogo dei modelli, errori ed eventi tipizzati
│   ├── application/  TranscriptionService, run, libreria dei modelli, preferenze, decodifica del WAV
│   └── infrastructure/  motore transcribe.cpp, cache Hugging Face, ricerca dei file dei modelli, run store su disco
└── wiring.rs         compone i servizi e sceglie la piattaforma

src-rune/src/
├── main.rs           avvio, tray, uscita
├── app/              State con le due schermate, layout, pannello log, manutenzione
├── ui/               widget, Confirmation, UiHost, lavoro in background, testi degli errori comuni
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
- **Thread della finestra**: gli handler girano sul thread che disegna la finestra. Ciò che può aspettare un disco, anche di rete, o un dispositivo passa da `UiHost::background`; `background_last` scarta le risposte superate da una richiesta più recente ([background.rs](../src-rune/src/ui/background.rs)). Restano sul thread della finestra le letture e scritture del profilo locale (`config.json` e i checkpoint) e, quando è acceso, il [log di diagnostica](./logging.md) che lo stop scrive accanto al WAV.

Le regole sono verificate da [`core/tests/module_boundaries.rs`](../core/tests/module_boundaries.rs) e [`src-rune/tests/module_boundaries.rs`](../src-rune/tests/module_boundaries.rs), eseguiti da `cargo test --locked`.

## Profilo e persistenza

La shell risolve la directory di configurazione di `com.andrea.qaptar`, o `QAPTAR_PROFILE_DIR` se impostata. Ogni modulo legge e scrive la propria sezione di `config.json` tramite `PreferencesStore`. I run di trascrizione stanno nella directory `transcriptions/` e si ritrovano da un hash del percorso canonico del WAV (`compute_run_state_path`). Le opzioni dei run e le impostazioni di trascrizione si salvano così come è il loro tipo, [`TranscriptionOptions`](../core/src/transcription/domain/mod.rs): modello, lingua e la spunta «A capo quando cambia chi parla» (`speaker_lines`). Una sezione di `config.json` che non si legge vale come i suoi default; un checkpoint con un'altra `RUN_STATE_SCHEMA_VERSION` è rifiutato.

## Flussi principali

### Registrazione

1. La shell chiede a `RecordingService` il modo di cattura: l’app scelta o il mix di sistema. Una registrazione di un’app salvata diventa mix di sistema dove la piattaforma non registra le app.
2. Il servizio sceglie la modalità del microfono e, per una singola app, [aspetta il suo audio](../core/src/recording/application/capture_target/wait_for_audio.rs). A ogni controllo cerca l’app tra i processi di quel momento. Se l’app si chiude, l’attesa continua finché l’app torna o l’utente ferma la registrazione.
3. Il servizio passa al registratore un `ResolvedCaptureTarget` che identifica il mix oppure l’app con il suo PID. Il timer parte alla conferma di avvio dei flussi. L’adattatore mixa in f32 e passa i campioni alla pipeline, che converte verso il profilo e scrive il WAV in streaming.
4. Lo stop chiude il WAV; se non termina entro il timeout, il servizio forza l’arresto e segnala il WAV parziale.

Per filtrare le app con audio attivo, [`ProcessesPort`](../core/src/recording/application/ports/processes.rs) restituisce insieme i processi e i PID con un’uscita attiva. Su macOS anche l’attesa usa questi dati, ottenuti con una sola lettura dell’elenco dei client Core Audio per controllo. Su Windows l’attesa legge la tabella dei processi e usa la sonda WASAPI per misurare il picco e provare l’attivazione.

Su macOS il selettore, l’attesa, il tap e il microfono Auto usano la [stessa associazione tra client audio e app](../core/src/recording/infrastructure/macos/processes.rs). Per i processi figli si risale al padre. Per i servizi XPC come `com.apple.WebKit.GPU`, [avviati da launchd per conto di un’app](https://developer.apple.com/documentation/security/applying-launch-environment-and-library-constraints), Qaptar cerca a runtime la funzione non documentata `responsibility_get_pid_responsible_for_pid` di `libSystem`. Se manca o il PID dell’app responsabile non è valido, il servizio viene escluso. Due app possono usare lo stesso eseguibile XPC.

Il [monitor dell’app](../core/src/recording/infrastructure/macos/capture/app.rs) aggiorna ogni 200 ms gli oggetti Core Audio da includere. Durante le pause la lista può svuotarsi senza includere le altre app. Il modo Auto segue l’attività di ingresso dello stesso gruppo. Quando l’app esce, il WAV viene chiuso. Il mix di sistema e la registrazione per app usano la [stessa pipeline di cattura](../core/src/recording/infrastructure/macos/capture/mod.rs).

Per i profili PCM16 la pipeline scrive il segnale al livello catturato, senza curve: aggiunge il dither TPDF e, nella conversione a 16 bit, taglia a fondo scala ciò che lo supera ([output.rs](../core/src/recording/infrastructure/pipeline/output.rs), [quantize.rs](../core/src/shared/audio/dsp/quantize.rs)). Il path Windows con microfono è descritto in [recording_event_sync.md](./recording_event_sync.md).

### Trascrizione

1. L’utente sceglie un WAV; se ha già un run, `TranscriptionService` lo riapre invece di avviarne uno nuovo. Per trascrivere di nuovo il WAV serve una richiesta esplicita: `TranscriptionService::restart` avvia un run nuovo, che al passo 5 prende il posto di quello finito o con un checkpoint illeggibile. Se il job fallisce o viene fermato prima, il run di prima resta dov’era.
2. Prima di avviare o riprendere, il servizio controlla che il modello del run e il rilevatore del parlato siano sul computer, e per un run con gli a capo anche il riconoscitore dei parlanti (vedi [Modelli](#modelli)). Se uno manca e la richiesta non consente il download, non avvia nulla e risponde `ModelError::Missing` con il primo file che manca; la shell chiede se scaricarlo o cercarlo in una cartella.
3. Il servizio legge il WAV un secondo alla volta tramite `WavSourcePort`, lo porta a mono e lo ricampiona a 16 kHz mentre legge: in memoria resta solo il risultato, circa 230 MB per ora di registrazione ([wav_decode.rs](../core/src/transcription/application/wav_decode.rs)).
4. Pianifica i chunk ([`compute_chunk_plan`](../core/src/transcription/domain/run_plan.rs)) e salva lo stato del run tramite `RunStorePort`; se sostituisce un altro run, lo salva al passo 5. Fa come la trascrizione dei file lunghi di Cohere (`_split_audio_chunks_energy`): chunk di al massimo 35 s, senza sovrapposizione, ciascuno tagliato nella finestra di 0,1 s più silenziosa dei suoi ultimi 5 s, perché Cohere sbaglia le parole intorno a un taglio che cade dentro una parola.
5. Trova i file del run ([`run_files`](../core/src/transcription/domain/model_catalog.rs)), o li scarica se consentito, con il progresso del download, e fa caricare il modello al motore, che dice su quale dispositivo calcola. Se il run ne sostituisce un altro, sposta quello di prima in `transcriptions/recovery/` ([`REPLACED_RUNS_DIR`](../core/src/transcription/domain/runs.rs)), lo riporta con `OldRunArchived` e salva quello nuovo al suo posto.
6. Trascrive un chunk alla volta con `TranscriptionEnginePort`, aggiornando lo stato del run. Prima chiede al rilevatore se nel chunk c'è parlato, facendogli ascoltare il chunk portato a −20 dBFS RMS ([detector_level.rs](../core/src/transcription/domain/detector_level.rs)): la risposta del rilevatore dipende dal livello, e in un parlato debole o lontano che il modello trascrive non ne sente. Il modello riceve il chunk come è stato registrato. Se il rilevatore non sente parlato, il modello non trascrive il chunk, il chunk resta senza testo e il job lo riporta con `ChunkWithoutSpeech`, perché su audio senza parlato un modello può scrivere parole mai dette. Un chunk che il motore tronca, perché Cohere scrive al massimo 512 token per chiamata e una decodifica in loop arriva a quel tetto, viene diviso in due nella finestra di 0,1 s più silenziosa dei 5 s intorno alla sua metà ([`halving_point`](../core/src/transcription/domain/run_plan.rs)) e le metà si trascrivono come chunk; se il motore tronca anche una metà, il run tiene quello che il motore ne aveva scritto, fino alla prima copia di ciò che ha cominciato a ripetere ([`without_loop`](../core/src/transcription/domain/transcript_filters.rs)), e il job avvisa con `PartialTranscript`. Il primo chunk che fallisce ferma il job; riprendendo, il servizio trascrive i chunk mai raggiunti e di nuovo quelli falliti ([`ChunkStatus::awaits_transcription`](../core/src/transcription/domain/run_state.rs)). Per ogni modello, su almeno 3 s di audio un testo di sola punteggiatura viene scartato senza avviso e un testo vuoto produce l’avviso `SuspiciousTranscript` ([transcript_filters.rs](../core/src/transcription/domain/transcript_filters.rs)). In un run con gli a capo il motore dà anche i tempi di ogni parola, che il checkpoint salva con il testo del chunk.
7. In un run con gli a capo, quando tutti i chunk sono fatti, chiede al motore chi parla quando nell'intera registrazione e salva l'esito nel checkpoint ([`Speakers`](../core/src/transcription/domain/run_state.rs)). Se il riconoscitore fallisce, il job avvisa con `SpeakersNotFound` e il testo resta un paragrafo; se il job viene fermato, il run resta da finire e la ripresa cerca solo i parlanti ([`TranscriptionRunState::next_step`](../core/src/transcription/domain/run_state.rs), da cui la shell decide se offrire la ripresa e cosa scrivere nell'elenco dei lavori).
8. Unisce i chunk (vedi [Unione dei chunk](#unione-dei-chunk)) e, a run finito, scrive il `.txt` finale. Se quel file manca, perché cancellato o mai scritto, aprire il run lo riscrive dal checkpoint ([`TranscriptionService::final_text`](../core/src/transcription/application/runs.rs)).

Gli eventi del job arrivano alla shell come `TranscriptionEvent`. C’è un solo job alla volta (trascrizione, download del modello o ricerca in una cartella), e un run interrotto si riprende dal suo stato.

## Modelli

I modelli non stanno nel repository. Il catalogo ([model_catalog.rs](../core/src/transcription/domain/model_catalog.rs)) è l'unico elenco dei modelli supportati: per ognuno un file GGUF di un repository di [`handy-computer`](https://huggingface.co/handy-computer) a un commit fissato, con nome, dimensione e hash blake3.

| Nella shell | Modello | File | Lingua |
| --- | --- | --- | --- |
| Accurato, il default | Cohere Transcribe 2.0, Q4_K_M | 1,40 GB | quella scelta nella barra, italiano per default, tra le 14 di `LANGUAGES` ([mod.rs](../core/src/transcription/domain/mod.rs)) |
| Veloce | Cohere Transcribe 2.0 nano, Q8_0 | 528 MB | come Accurato |

Il catalogo ha altri due file. Il rilevatore del parlato, che ogni run usa accanto al modello: Silero VAD v6.2, F32, 1,2 MB, che si scarica insieme al modello quando manca. Il riconoscitore dei parlanti, che serve solo ai run con gli a capo: Nemotron-3-Diarization, Q8_0, 109 MB, che si scarica quando un run lo chiede e non insieme al modello.

- **Presenza.** Un file del catalogo è sul computer quando il suo file sta nel percorso ricordato (chiave `transcription_models` di `config.json`, fuori dalle opzioni dei run e dai checkpoint) o nella cache Hugging Face (`HfHubModelStore`, `models--<repo>/snapshots/<commit>/<file>`, lo stesso formato di hf-hub e della libreria Python). Il controllo legge solo la dimensione: niente hash e niente rete.
- **Scegli cartella.** Percorre la cartella con le sottocartelle, calcola il blake3 solo dei file con una dimensione del catalogo e ricorda i file del catalogo trovati, anche rinominati.
- **Download.** Parte solo con il consenso dell'utente. Scarica nella cache i file mancanti, senza mai inviare token, riprende un download interrotto da `blobs/<etag>.incomplete` e confronta il file con il catalogo prima di metterlo nello snapshot. La cache si sposta con `HF_HUB_CACHE` o `HF_HOME`.
- **Opzioni dei run.** I nuovi run usano modello, lingua e a capo scelti nella barra della trascrizione, che si salvano appena cambiano. Un run interrotto riprende con le proprie.

Il motore ([transcribe_cpp_engine](../core/src/transcription/infrastructure/transcribe_cpp_engine/mod.rs)) tiene caricato il modello tra un chunk e l'altro e tra un job e l'altro, finché non cambia file. Calcola sulla GPU tramite Metal su Apple Silicon; nello zip per Windows tramite Vulkan se il driver video lo offre, altrimenti sulla CPU, con il modulo adatto alle istruzioni del processore ([Windows](../README.md#windows)). Sulla CPU usa metà dei processori logici, al massimo 4, come il default di whisper.cpp, per lasciare il sistema reattivo; transcribe.cpp da solo ne userebbe fino a 8. Un job fermato interrompe anche il chunk in corso. Il riconoscitore dei parlanti si carica invece a ogni run che lo usa, con il preset offline dei suoi autori, e riceve l'audio 10 s alla volta, che danno gli stessi turni dell'audio intero con molta meno memoria.

## Unione dei chunk

[merge_chunks.rs](../core/src/transcription/domain/merge_chunks.rs) unisce i chunk in un paragrafo: i chunk non si sovrappongono e i testi si accostano, separati da uno spazio, o senza in giapponese e cinese, come fa la trascrizione dei file lunghi di Cohere.

Un run con gli a capo i cui parlanti sono stati trovati va invece a capo dove cambia chi parla, con una riga che comincia con «— », senza nomi ([speaker_lines](../core/src/transcription/domain/speaker_lines/mod.rs)). I tempi delle parole passano dal chunk alla registrazione; i turni si ripuliscono come nel runtime C++ di NVIDIA, ogni parola prende il parlante dei suoi primi 160 ms e poi tre correzioni di mlx-meeting-transcriber riportano al loro parlante le parole isolate, quelle ai bordi di una frase e quelle sovrapposte. Le fonti e i valori stanno nei file del modulo, uno per passo. Il testo di un chunk senza tempi delle parole resta sulla riga che lo precede.

La stessa unione dà il testo che il job restituisce, anche fermato a metà, e quello del `.txt` finale.

## Riferimenti

- Specifica prodotto: [PRODUCT.md](../PRODUCT.md)
- Errori: [error_handling.md](./error_handling.md)
- Log e diagnostica: [logging.md](./logging.md)
