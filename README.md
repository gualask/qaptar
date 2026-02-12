# qaptar

`qaptar` è una app desktop (Tauri + Rust) per registrare audio in background, pensata per l’uso quotidiano e per pipeline di trascrizione/archiviazione:

- cattura l’audio **in uscita**:
  - **Windows (v1):** system-mix + per-app (best-effort per processo/istanza)
  - **Linux/macOS (v1):** pianificato (al momento backend di sviluppo)
- opzionalmente include il **microfono** (`off|on|auto`):
  - `auto` (gated) è supportato su **Windows per-app**; su system-mix viene trattato come `on`
- genera file **WAV** di alta qualità, con profili semplici:
  - `speech` (16k/mono/pcm16) — default, ottimizzato per trascrizione
  - `standard` (48k/stereo/pcm16)
  - `studio` (48k/stereo/float32)

Il progetto è in fase MVP: l’interfaccia è una **GUI/tray** con lista processi, start/stop e log viewer.

## Documentazione

- Specifica di prodotto (dettagli funzionali, profili audio, UX): [project.md](project.md)
- Note architetturali (vertical slices + ports/adapters minimale): [docs/architecture.md](docs/architecture.md)
- Pipeline recording Windows (WASAPI event-driven + sync/auto-healing): [docs/recording_event_sync.md](docs/recording_event_sync.md)
- Logging tecnico e diagnostica sessione: [docs/logging.md](docs/logging.md)
- Piano di implementazione trascrizione locale (Whisper via ORT, chunking, resume/redo, VAD): [plan.md](plan.md)

## Sviluppo (WIP)

Requisiti: vedi i prerequisiti Tauri per il tuo OS: https://tauri.app/start/prerequisites/

- Install deps: `pnpm install`
- Dev: `pnpm tauri dev`
- Build: `pnpm tauri build`

Il prototipo precedente è stato archiviato in `OLD/`.
