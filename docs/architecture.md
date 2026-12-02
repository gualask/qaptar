# Architettura (target “B”: vertical slices + ports/adapters minimale)

Qaptar è un’app desktop Rune che usa il crate Rust `qaptar-core` per registrare audio e trascrivere WAV con Parakeet ONNX. Il core organizza i servizi in vertical slices e usa port e adapter per le dipendenze sostituibili.

## Principi

- **Slice alte, non micro-slice**: separazione forte tra `recording` e `transcription`, senza frammentare in troppi layer se non porta valore.
- **Ports solo quando necessari**: definire un port quando prevediamo ≥2 implementazioni (CPU/GPU, downloader mock, ecc.) o quando vogliamo testare l’orchestrazione senza dipendenze reali.
- **Infrastructure = adapter concreti**: qualsiasi cosa che tocchi OS, filesystem, rete, librerie esterne pesanti o formati file vive in infrastructure.
- **Windows-first, cross-platform-friendly**: codice Windows-only sotto `#[cfg(windows)]` e in percorsi `windows/…` quando ha senso; il resto deve poter vivere senza assumere Win32/COM.
- **Cerimonia minima**: niente cartelle “inbound/outbound” obbligatorie; l’“inbound” è negli handler della shell.

## Struttura

Il workspace Cargo contiene [il core](../core/Cargo.toml) e [l’app Rune](../src-rune/Cargo.toml). Il core si verifica con `cargo test --locked -p qaptar-core` dalla radice.

### `core/src/features/`
Contiene le feature (vertical slices). Ogni feature espone principalmente il proprio service/use-case e nasconde il resto.

- `core/src/features/recording/`
  - `service/`: `RecordingService` (start/stop, stato, log, output WAV)
  - `usecases/`: logica specifica (es. risoluzione per-app su Windows)
  - `ports/`: contratti verso l’esterno (recorder/audio sessions/processes/render devices/…)
  - `dto/`: tipi scambiati con UI/infra (es. `ProcessInfo`, `RenderDeviceInfo`)

- `core/src/features/transcription/`
  - `domain/`: `Transcript`, `TranscriptionOptions`, `ModelRef`, run state, modelli supportati, policy di scelta precisione Parakeet (`parakeet_choice`)
  - `service/`: `TranscriptionService` (start/resume/redo, job runner a chunk, progress/log)
  - `usecases/`: run state su disco (piano chunk, salvataggio atomico, txt finale), decode WAV → mono 16 kHz
  - `ports/`: punti di sostituibilità
    - `TranscriptionEnginePort` (ORT Parakeet TDT)
    - `ModelResolverPort` (download/cache modelli)
    - `HardwareProbePort` (capabilities host per la scelta precisione)
    - `WavSourcePort` (lettura WAV → f32 interleaved)

Regola: una feature non importa i dettagli interni di un’altra feature. L’unico punto “che vede tutto” è il wiring.

### `core/src/infrastructure/`
Adapter e dettagli di piattaforma/IO, organizzati per OS/tecnologia quando serve riuso o raggruppamento.

- `core/src/infrastructure/windows/recording/wasapi/`: WASAPI capture + plumbing (convenzione esistente)
- `core/src/infrastructure/macos/recording/`: capture system mix via CoreAudio process tap
- `core/src/infrastructure/transcription/`: engine ORT Parakeet TDT (EP DirectML best-effort su Windows, fallback CPU) e `HfHubModelResolver` (cache Hugging Face)
- `core/src/infrastructure/system/`: rilevamento hardware (`HostHardwareProbe`)
- `core/src/infrastructure/formats/`: writer/reader WAV + adapter dei port WAV (`FormatsWavToolsPort`, `FormatsWavSourcePort`)

Regola: `infrastructure` implementa i `ports` delle feature; non contiene logica di prodotto/UI.

### `core/src/shared/`
Cross-cutting *minimo* (usato da più feature), neutro rispetto a UI e Windows-specific.

Esempi: paths comuni (output/model dir), schema settings, payload eventi comuni, error mapping “generico”, diagnostica.

Regola: `shared` non deve dipendere da `interface` né da `infrastructure/windows/*`.

### `src-rune/src/`

La shell Rune presenta lo stato, gestisce tray e dialog e converte gli errori in messaggi per la UI. L’entry point usa il [wiring del core](../core/src/wiring.rs). I callback dei servizi aggiornano la vista tramite `AppHandle`.

La shell risolve la directory di configurazione di `com.andrea.qaptar`. Il core usa `config.json` e la directory `transcriptions/` e identifica i checkpoint a partire dal percorso canonico del WAV.

## Regole di dipendenza (in pratica)

- `features/*` può dipendere da `domain` e `shared`; **mai** da `infrastructure` o `interface`.
- `features/*/service` e `features/*/usecases` possono dipendere da `features/*/ports`.
- `infrastructure/**` dipende da `ports` e può dipendere da `shared`; non deve dipendere da `interface`.
- La shell usa i servizi e i tipi pubblici di `qaptar-core`. Il wiring del core collega i port agli adapter di piattaforma.

## Flussi principali

### Recording (esistente)

1. UI/commands seleziona un target (PID/finestra) e un profilo audio.
2. Pipeline Windows cattura render loopback e microfono (WASAPI).
3. Path con microfono (`mic_mode=on|auto`): capture **event-driven** (`AUDCLNT_STREAMFLAGS_EVENTCALLBACK`) con allineamento timestamp-based tra render e mic.
4. Mic gating (`auto`) decide se includere il microfono in base a sessioni attive.
5. Mixdown in f32 con headroom conservativo, conversione/resampling verso il profilo.
6. Scrittura WAV streaming e finalize dell’header a fine registrazione.

Nota qualità (MVP):
- Per output PCM16, qaptar applica un soft limiter conservativo prima della quantizzazione e usa TPDF dither durante la conversione float→PCM16.

Nota implementativa (stato attuale):
- Il path `with_mic` è event-driven con sync controller + auto-healing.
- Il path `render_only` (`mic_mode=off`) è event-driven.
- Dettagli: [recording_event_sync.md](./recording_event_sync.md)

### Transcription

1. L’utente seleziona un file WAV (file picker UI).
2. La shell invoca il servizio per avviare, riprendere o rifare un blocco.
3. `TranscriptionService` (job runner):
   - decodifica il WAV via `WavSourcePort` e lo porta a mono 16 kHz
   - pianifica i chunk (lunghezza + overlap) e salva il run state JSON in modo atomico
   - sceglie la precisione Parakeet (`resolve_parakeet_choice`, con capabilities da `HardwareProbePort`)
   - risolve il modello tramite `ModelResolverPort` (download/cache con progress)
   - invoca `TranscriptionEnginePort` chunk per chunk, aggiornando run state e progress
   - a run completo genera il `.txt` finale
   - emette stato/log/chunk verso UI via eventi

Non c’è “job queue”: una trascrizione attiva alla volta; i run interrotti si riprendono da run state.

## Modelli: download, cache, fallback

- I modelli non vivono in repo: vengono scaricati dalla cache Hugging Face (`HfHubModelResolver`, configurabile via env `hf-hub`).
- Scelta execution provider: DirectML best-effort su Windows con fallback CPU; CPU altrove.

## Stato attuale

La logica “di prodotto” vive in `core/src/features/`, il cross-cutting (settings/error/paths/diagnostica) in `core/src/shared/`, i tipi puri condivisi (audio, capture, hardware, DSP) in `core/src/domain/`.

La parte platform-specific resta sotto `core/src/infrastructure/<os>/**`: `windows/recording/wasapi/` è la home del WASAPI code, `macos/recording/` quella del CoreAudio tap.

## Riferimenti

- Specifica prodotto: [PRODUCT.md](../PRODUCT.md)
- Logging/diagnostica: [logging.md](./logging.md)
