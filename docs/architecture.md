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
  - `domain/`: `Transcript`, `Segment`, `TranscriptionConfig`, `ModelRef`, stati/progress
  - `application/`: `TranscriptionService` (WAV → segmenti → output + progress)
  - `ports/`: punti di sostituibilità
    - `TranscriptionEngine` (CPU baseline oggi, DirectML domani)
    - `ModelStore` (download/cache/verifica)
    - (opzionale) `AudioSource` se in futuro supporti streaming PCM oltre al WAV
  - `infrastructure/` (solo se utile): adapter cross-platform *che appartengono solo alla feature*

Regola: una feature non importa i dettagli interni di un’altra feature. L’unico punto “che vede tutto” è il wiring.

### `src-tauri/src/infrastructure/`
Adapter e dettagli di piattaforma/IO, organizzati per OS/tecnologia quando serve riuso o raggruppamento.

- `src-tauri/src/infrastructure/windows/recording/wasapi/`: WASAPI capture + plumbing (convenzione esistente)
- `src-tauri/src/infrastructure/transcription/whispercpp/`: engine CPU baseline (cross-platform)
- `src-tauri/src/infrastructure/windows/transcription/directml/`: engine DirectML (Windows-only, best-effort)
- `src-tauri/src/infrastructure/transcription/model_store_fs/`: cache modelli su filesystem (app data dir), checksum, versioni
- `src-tauri/src/infrastructure/formats/`: writer/reader (WAV già esistente; eventuali SRT/VTT/JSON se condivisi)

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

- `features/*` può dipendere da `domain` e `shared`.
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
- Il path `render_only` (`mic_mode=off`) è ancora a polling e verrà allineato in un passo successivo.
- Dettagli: [recording_event_sync.md](./recording_event_sync.md)

### Transcription (nuova, “app separata”)

1. L’utente seleziona un file WAV (file picker UI).
2. UI chiama un comando Tauri “start transcription” passando `path` + `TranscriptionConfig`.
3. `TranscriptionService`:
   - valida input (formato, durata, sample rate) e prepara eventuale pre-processing (es. mono/resample)
   - risolve modello tramite `ModelStore` (download/cache/verifica)
   - invoca `TranscriptionEngine` (CPU baseline; se disponibile, DirectML best-effort)
   - produce `Transcript` e scrive output (JSON + eventuale SRT/VTT)
   - emette progress/segmenti verso UI via eventi

Non c’è “job queue”: la trascrizione è un’azione esplicita su un WAV scelto dall’utente. Se serve concorrenza, il wiring decide policy (es. una trascrizione attiva alla volta).

## Modelli: download, cache, fallback

- I modelli non vivono in repo: vengono scaricati in una directory sotto app data (via `ModelStore`).
- `ModelStore` gestisce: path, versioni, checksum, pulizia (se necessaria).
- Scelta engine:
  - default: CPU (robusto su notebook Intel con iGPU)
  - best-effort: DirectML (solo se disponibile e stabile) mantenendo la stessa interfaccia `TranscriptionEngine`

## Stato attuale

`src-tauri/src/application/` non è più usata: la logica “di prodotto” per il recording vive in `src-tauri/src/features/recording/`, mentre il cross-cutting (settings/error/paths/diagnostica) vive in `src-tauri/src/shared/`.

La parte Windows-only resta sotto `src-tauri/src/infrastructure/windows/**` (convenzione “A”), e in particolare `src-tauri/src/infrastructure/windows/recording/wasapi/` resta la home del WASAPI code.

## Riferimenti

- Specifica prodotto: [project.md](../project.md)
- Piano trascrizione locale (Whisper via ORT): [plan.md](../plan.md)
- Logging/diagnostica: [logging.md](./logging.md)
