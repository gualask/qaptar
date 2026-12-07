# TODO

## Spunti da VoiceStudio (analisi 2026-10-10)

Repo: https://github.com/debpalash/VoiceStudio — **AGPL-3.0**: prendere idee, non copiare codice.

Overlap con qaptar limitato alla trascrizione post-registrazione (la loro capture è solo dettatura da microfono, niente audio di sistema).

### 1. Ripetizioni tra chunk di trascrizione (priorità alta)

Il merge dei blocchi usa il [taglio al centro della sovrapposizione](core/src/transcription/domain/merge_chunks.rs).

- [x] Verificare il merge con timestamp su WAV parlati e applicare il taglio al punto medio dell’overlap.
- [ ] Verificare sul parlato le giunzioni senza timestamp, includendo frase continua, pausa e ripetizione intenzionale.
- [x] Usare gli indici temporali dei token per costruire e conservare i tempi delle parole anche quando l’utente richiede solo testo. Usarli per il merge e riservare `return_timestamps` alla presentazione. Preservare il testo delle trascrizioni già salvate senza tempi. [Unione dei chunk](core/src/transcription/domain/merge_chunks.rs)
- Riferimento difensivo in VoiceStudio: `backend/services/segmentation.py` → `deduplicate_chunk_segments` (rimuove parole solo se coincidono testo + tempo entro 0,35 s, con almeno 3 match consecutivi).

### 2. Diarizzazione (se/quando la si aggiunge)
Pattern in `backend/services/segmentation.py:608-860`:
1. turni `(start, end, speaker)` dal diarizzatore;
2. speaker per **parola** = massimo overlap, fallback sul turno che contiene il punto medio;
3. fill avanti/indietro delle parole scoperte + smoothing dei salti di una sola parola;
4. re-split dei segmenti al cambio speaker (segmenti mono-speaker invariati).

Logica pura, adatta a `domain/` in Rust con unit test.

Runtime: VoiceStudio usa audio.cpp **via CLI come subprocess** (`backend/services/diarization_native.py`), con Sortformer **v1** 4spk Q8_0, pubblico su HF `audio-cpp/audio.cpp-gguf` (la v2.1 invece non è ridistribuibile). Il loro limite è 120 s (`MAX_V1_AUDIO_SECONDS`): da verificare se la v1 regge registrazioni lunghe di riunioni.

### 3. Segmenti leggibili / export SRT-VTT (solo se servirà)
Oggi `Segment` in qaptar è word-level. Regole utili in `backend/services/segmentation.py` (intestazione):
- mai spezzare una parola;
- preferire il taglio a punteggiatura forte, poi debole, poi tra parole;
- durata 1,5–9 s (ideale 4,5 s);
- merge dei frammenti col vicino dello stesso speaker;
- mai unire speaker diversi.

## Questioni aperte su registrazione e trascrizione (2026-11-29)

### Registrazioni lunghe e limite RIFF (priorità alta)

Il writer scrive i campioni prima di controllare l’overflow del contatore a 32 bit. Anche la chiusura calcola `44 + data_bytes` a 32 bit. Vicino a 4 GiB, i dati su disco possono superare la dimensione dichiarata nell’intestazione. A 48 kHz stereo la soglia calcolata è circa 3 h 06 min in Studio (Float32) e 6 h 13 min in Standard (PCM16). [Writer WAV](core/src/shared/wav/writer.rs) · [Intestazione RIFF](core/src/shared/wav/header.rs) · [Profili audio](core/src/recording/domain/audio_profile.rs)

Quale comportamento adottare alla soglia? Valutare il controllo prima di ogni scrittura e la rotazione su un nuovo WAV al confine di un frame. Verificare che entrambi i file si riaprano e che la somma dei frame corrisponda a quelli inviati. Se serve un file unico, valutare RF64 anche nel lettore. [Specifica EBU RF64](https://tech.ebu.ch/publications/tech3306)

### Memoria e costo del comando Rifai (priorità media)

Anche per rifare un singolo chunk, Qaptar carica l’intero WAV, lo converte in mono e, se necessario, lo ricampiona. Per un’ora stereo a 48 kHz, il solo vettore iniziale di campioni `f32` occupa 1,29 GiB. Nel ricampionamento, ogni `drain` iniziale sposta i campioni rimanenti. [Percorso Rifai](core/src/transcription/application/service/job_runner.rs) · [Conversione WAV](core/src/transcription/application/wav_decode.rs)

Quanto si guadagna su una riunione di un’ora? Misurare tempo e picco di memoria per rifare 30 s. Confrontare prima lo scorrimento tramite indice, poi la lettura a blocchi limitata all’intervallo richiesto con margine per il ricampionatore. Confrontare i campioni ai bordi con quelli ottenuti dalla conversione integrale.

## Build Windows con transcribe.cpp (2026-12-06)

La build Windows non è ancora stata avviata su Windows. [Build Windows](.github/workflows/build-windows.yml) · [Motore](core/src/transcription/infrastructure/transcribe_cpp_engine/mod.rs)

- I workflow partono da GitHub Actions? Serve un primo avvio manuale di Alpha: controlli su macOS e Windows, compilazione con Vulkan, pubblicazione della pre-release `alpha`.
- Su Windows, lo zip si avvia e trascrive? Serve una prova con GPU Vulkan e una su un computer o una VM senza driver Vulkan, leggendo nel log `Modello pronto su …` e confrontando i tempi con la CPU.
- La cattura per app si apre già nel formato del WAV con `AUTOCONVERTPCM`, come nell'esempio Microsoft ApplicationLoopback; audio di sistema e microfono si aprono nel formato del dispositivo e li converte Qaptar. Funziona su Windows? Serve una prova con audio di sistema e con cattura per app, entrambe con il microfono acceso, anche con un microfono a più canali o un'uscita 5.1, che prima interrompevano la registrazione. La cattura per app non riprova più sull'uscita per le comunicazioni quando l'audio arriva tutto a zero: se registra silenzio, la causa va cercata qui. [Apertura dei flussi](core/src/recording/infrastructure/windows/capture/wasapi/recording/client_init.rs)
- Lo zip deve includere le licenze delle dipendenze (ggml, transcribe.cpp, crate Rust)? Serve decidere se generarle in CI, per esempio con `cargo-about`.

## Valutazioni correlate (2026-10-10)

- **Whistle** — https://huggingface.co/Cactus-Compute/whistle. Scartato: FLEURS ~21 WER vs ~11–13 di Parakeet. Da riconsiderare solo per un'eventuale anteprima live durante la registrazione.
