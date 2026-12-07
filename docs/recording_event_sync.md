# Recording Windows: Event-Driven + Sync/Auto-Healing

Questo documento descrive la pipeline di registrazione audio su Windows, event-driven sia nel path con microfono (`with_mic`) sia in quello solo render (`render_only`).

## Ambito

- Piattaforma: Windows (WASAPI)
- Path coperti:
  - registrazione con microfono (`mic_mode=on|auto`)
  - registrazione solo render (`mic_mode=off`)
- Target coperti: per-app e system-mix

## Perché event-driven

- Ridurre scricchiolii/glitch dovuti a polling e drift tra clock render/mic
- Stabilizzare l’allineamento temporale in sessioni lunghe
- Migliorare robustezza sotto jitter o carico CPU variabile
- Mantenere compatibilità con mic gating (`auto`) e profili output (`speech|standard|studio`)

## Pipeline (with_mic)

1. Inizializzazione client render + mic in shared mode con `AUDCLNT_STREAMFLAGS_EVENTCALLBACK`. Il mic si apre nel formato del dispositivo; se canali o frequenza differiscono da quelli del render, li converte un `FrameConverter` ([frame_converter.rs](../core/src/shared/audio/dsp/frame_converter.rs)) prima dell’allineamento.
2. Creazione event handle dedicati (`render_event`, `mic_event`).
3. Loop principale:
   - attesa sul primo tra `render_event` e `mic_event` (timeout breve),
   - check non bloccante sull’altro,
   - drain pacchetti con timestamp QPC.
4. Conversione timestamp QPC -> sample index.
5. Allineamento mic/render tramite `SyncController`:
   - offset iniziale,
   - push timed packet su coda mic,
   - align coda mic alla timeline render.
6. Mix render+mic in f32 con envelope del gate e concealment corto sui gap mic.
7. Scrittura streaming nel WAV pipeline.

Riferimenti codice:
- [with_mic.rs](../core/src/recording/infrastructure/windows/capture/wasapi/recording/with_mic.rs)
- [with_mic/sync_controller/](../core/src/recording/infrastructure/windows/capture/wasapi/recording/with_mic/sync_controller/)
- [mixer.rs](../core/src/shared/audio/dsp/mixer.rs)

## Pipeline (render_only)

Anche il path `render_only` usa callback/event-driven WASAPI:

1. inizializzazione `IAudioClient` con `AUDCLNT_STREAMFLAGS_EVENTCALLBACK`,
2. `SetEventHandle` su client render,
3. loop con `WaitForSingleObject(render_event, timeout)`,
4. drain packet render e push nel WAV pipeline.

Riferimento codice:
- [render_only.rs](../core/src/recording/infrastructure/windows/capture/wasapi/recording/render_only.rs)

## Coda mic e comportamento in assenza render

- La coda mic è bounded (5 s di campioni, `max_mic_samples` in [recorder/mod.rs](../core/src/recording/infrastructure/windows/capture/wasapi/recording/with_mic/recorder/mod.rs)).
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

Gli eventi `mic_sync_*` e `mic_mix_diagnostics`, con le metriche e la loro lettura, sono descritti in [logging.md](./logging.md#diagnostica-sync-e-mix-del-microfono-windows).

## Compatibilità funzionale

- Target capture:
  - per-app: supportato
  - system-mix: supportato
- Mic mode:
  - `on`: supportato
  - `auto` (gated): supportato
  - `off`: usa path `render_only` (event-driven)
- Profili output:
  - `speech`: supportato. Per un’app, il flusso si apre già a 16 kHz mono e converte Windows; il mix di sistema si apre nel formato del dispositivo e lo converte la pipeline DSP ([client_init.rs](../core/src/recording/infrastructure/windows/capture/wasapi/recording/client_init.rs))
  - `standard`: supportato
  - `studio`: supportato

## Limiti noti / prossimi passi

- Continuare monitoraggio sul comportamento in sessioni molto lunghe o sotto carico CPU elevato.
