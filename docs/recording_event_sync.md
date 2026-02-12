# Recording Windows: Event-Driven + Sync/Auto-Healing

Questo documento descrive il comportamento attuale della pipeline di registrazione audio su Windows nel path con microfono (`with_mic`), dopo la migrazione da polling a callback/event-driven.

## Ambito

- Piattaforma: Windows (WASAPI)
- Path coperti:
  - registrazione con microfono (`mic_mode=on|auto`)
  - registrazione solo render (`mic_mode=off`)
- Target coperti: per-app e system-mix

## Obiettivi della migrazione

- Ridurre scricchiolii/glitch dovuti a polling e drift tra clock render/mic
- Stabilizzare l’allineamento temporale in sessioni lunghe
- Migliorare robustezza sotto jitter o carico CPU variabile
- Mantenere compatibilità con mic gating (`auto`) e profili output (`speech|standard|studio`)

## Pipeline (with_mic)

1. Inizializzazione client render + mic in shared mode con `AUDCLNT_STREAMFLAGS_EVENTCALLBACK`.
2. Creazione event handle dedicati (`render_event`, `mic_event`).
3. Loop principale:
   - attesa su `render_event` (timeout breve),
   - check non bloccante su `mic_event`,
   - drain pacchetti con timestamp QPC.
4. Conversione timestamp QPC -> sample index.
5. Allineamento mic/render tramite `SyncController`:
   - offset iniziale,
   - push timed packet su coda mic,
   - align coda mic alla timeline render.
6. Mix render+mic in f32 con envelope del gate e concealment corto sui gap mic.
7. Scrittura streaming nel WAV pipeline.

Riferimenti codice:
- `src-tauri/src/infrastructure/windows/recording/wasapi/recording/with_mic.rs`
- `src-tauri/src/infrastructure/windows/recording/wasapi/recording/with_mic/sync_controller.rs`
- `src-tauri/src/domain/dsp/mixer.rs`

## Pipeline (render_only)

Anche il path `render_only` usa callback/event-driven WASAPI:

1. inizializzazione `IAudioClient` con `AUDCLNT_STREAMFLAGS_EVENTCALLBACK`,
2. `SetEventHandle` su client render,
3. loop con `WaitForSingleObject(render_event, timeout)`,
4. drain packet render e push nel WAV pipeline.

Riferimento codice:
- `src-tauri/src/infrastructure/windows/recording/wasapi/recording/render_only.rs`

## Coda mic e comportamento in assenza render

- La coda mic è bounded (finestra massima ~5s).
- Se supera il limite, scarta i sample più vecchi (comportamento ring-buffer).
- Se il render non produce pacchetti per un intervallo breve, il path `mic-only` drena la coda e continua a scrivere chunk mic.

Questo evita crescita infinita della coda e preserva la continuità della voce locale anche in tratti senza output remoto.

## Auto-healing (sync controller)

Il controller usa finestre diagnostiche per adattare la sincronizzazione:

- **Jitter tolerance adattiva** (bounded): aumenta con gap persistenti, diminuisce quando la sessione è pulita.
- **Target queue** stimato via EMA.
- **Offset drift correction** lenta e limitata:
  - applicata solo quando esiste anchor render (finestre con render samples),
  - disattivata quando manca riferimento render.

Questa policy evita correzioni aggressive durante silence render prolungato.

## Diagnostica (DebugLog)

Eventi principali:

- `mic_sync_offset_established`
- `mic_sync_autotune`
- `mic_mix_diagnostics`

Metriche chiave da osservare:

- `underflow_samples`
- `concealed_samples`
- `sync_late_drop_samples`
- `sync_gap_samples`
- `sync_jitter_absorbed_samples`
- `sync_jitter_tolerance_samples`
- `sync_target_queue_samples`
- `sync_offset_samples`

In condizioni stabili ci si aspetta gap/underflow/drop prossimi a zero (a parte assestamento iniziale).

## Compatibilità funzionale

- Target capture:
  - per-app: supportato
  - system-mix: supportato
- Mic mode:
  - `on`: supportato
  - `auto` (gated): supportato
  - `off`: usa path `render_only` (event-driven)
- Profili output:
  - `speech`: supportato (con downsample tramite pipeline DSP)
  - `standard`: supportato
  - `studio`: supportato

## Limiti noti / prossimi passi

- Continuare monitoraggio sul comportamento in sessioni molto lunghe o sotto carico CPU elevato.
