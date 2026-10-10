# Architettura (target “B”: vertical slices + ports/adapters minimale)

Questo progetto rimane un **modular monolith** (un solo binario Tauri), ma organizza il backend Rust in **vertical slices** a grana grossa (feature), mantenendo una variante **low-ceremony** di Hex/Clean (ports & adapters) *solo dove serve sostituibilità*.

Obiettivo immediato: aggiungere **trascrizione locale** (input WAV → trascrizione) funzionante esplicitamente su **Windows** (CPU baseline), con spazio per future implementazioni (es. DirectML/GPU best-effort) e per un futuro supporto cross-platform.

## Principi

- **Slice alte, non micro-slice**: separazione forte tra `recording` e `transcription`, senza frammentare in troppi layer se non porta valore.
- **Ports solo quando necessari**: definire un port quando prevediamo ≥2 implementazioni (CPU/GPU, downloader mock, ecc.) o quando vogliamo testare l’orchestrazione senza dipendenze reali.
- **Infrastructure = adapter concreti**: qualsiasi cosa che tocchi OS, filesystem, rete, librerie esterne pesanti o formati file vive in infrastructure.
- **Windows-first, cross-platform-friendly**: codice Windows-only sotto `#[cfg(windows)]` e in percorsi `windows/…` quando ha senso; il resto deve poter vivere senza assumere Win32/COM.
- **Cerimonia minima**: niente cartelle “inbound/outbound” obbligatorie; l’“inbound” è già esplicito in `interface/commands`.

## Struttura (target)

Backend Rust (Tauri) vive sotto `src-tauri/src/`.

### `src-tauri/src/features/`
Contiene le feature (vertical slices). Ogni feature espone principalmente il proprio service/use-case e nasconde il resto.

- `src-tauri/src/features/recording/`
  - `service/`: `RecordingService` (start/stop, stato, log, output WAV)
  - `usecases/`: logica specifica (es. risoluzione per-app su Windows)
  - `ports/`: contratti verso l’esterno (recorder/audio sessions/processes/render devices/…)
  - `dto/`: tipi scambiati con UI/infra (es. `ProcessInfo`, `RenderDeviceInfo`)

- `src-tauri/src/features/transcription/`
  - `domain/`: `Transcript`, `TranscriptionOptions`, `ModelRef`, run state, modelli supportati, policy di scelta precisione Parakeet (`parakeet_choice`)
  - `service/`: `TranscriptionService` (start/resume/redo, job runner a chunk, progress/log)
  - `usecases/`: run state su disco (piano chunk, salvataggio atomico, txt finale), decode WAV → mono 16 kHz
  - `ports/`: punti di sostituibilità
    - `TranscriptionEnginePort` (ORT Parakeet TDT)
    - `ModelResolverPort` (download/cache modelli)
    - `HardwareProbePort` (capabilities host per la scelta precisione)
    - `WavSourcePort` (lettura WAV → f32 interleaved)

Regola: una feature non importa i dettagli interni di un’altra feature. L’unico punto “che vede tutto” è il wiring.

### `src-tauri/src/infrastructure/`
Adapter e dettagli di piattaforma/IO, organizzati per OS/tecnologia quando serve riuso o raggruppamento.

- `src-tauri/src/infrastructure/windows/recording/wasapi/`: WASAPI capture + plumbing (convenzione esistente)
- `src-tauri/src/infrastructure/macos/recording/`: capture system mix via CoreAudio process tap
- `src-tauri/src/infrastructure/transcription/`: engine ORT Parakeet TDT (EP DirectML best-effort su Windows, fallback CPU) e `HfHubModelResolver` (cache Hugging Face)
- `src-tauri/src/infrastructure/system/`: rilevamento hardware (`HostHardwareProbe`)
- `src-tauri/src/infrastructure/formats/`: writer/reader WAV + adapter dei port WAV (`FormatsWavToolsPort`, `FormatsWavSourcePort`)

Regola: `infrastructure` implementa i `ports` delle feature; non contiene logica di prodotto/UI.

### `src-tauri/src/shared/`
Cross-cutting *minimo* (usato da più feature), neutro rispetto a UI e Windows-specific.

Esempi: paths comuni (output/model dir), schema settings, payload eventi comuni, error mapping “generico”, diagnostica.

Regola: `shared` non deve dipendere da `interface` né da `infrastructure/windows/*`.

### `src-tauri/src/interface/`
Boundary (Tauri). Qui entrano le richieste della UI e qui si mappano errori/risposte.

- `src-tauri/src/interface/commands/`: comandi Tauri per avviare/fermare recording e per avviare trascrizione da WAV selezionato
- `src-tauri/src/interface/ui/` e wiring: composition root (costruzione servizi, passaggio dipendenze)

Regola: niente logica di dominio qui; solo parsing, chiamate ai servizi, emissione eventi/progress.

## Regole di dipendenza (in pratica)

- `features/*` può dipendere da `domain` e `shared`; **mai** da `infrastructure` o `interface`.
- `features/*/service` e `features/*/usecases` possono dipendere da `features/*/ports`.
- `infrastructure/**` dipende da `ports` e può dipendere da `shared`; non deve dipendere da `interface`.
- `interface/**` dipende da `features/**` e da `shared`; evita di dipendere direttamente da `infrastructure/**` (tranne nel wiring).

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
2. UI chiama `transcription_start` (oppure `transcription_resume` / `transcription_redo_chunk` su un run esistente).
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

La logica “di prodotto” vive in `src-tauri/src/features/`, il cross-cutting (settings/error/paths/diagnostica) in `src-tauri/src/shared/`, i tipi puri condivisi (audio, capture, hardware, DSP) in `src-tauri/src/domain/`.

La parte platform-specific resta sotto `src-tauri/src/infrastructure/<os>/**`: `windows/recording/wasapi/` è la home del WASAPI code, `macos/recording/` quella del CoreAudio tap.

## Riferimenti

- Specifica prodotto: [PRODUCT.md](../PRODUCT.md)
- Logging/diagnostica: [logging.md](./logging.md)
