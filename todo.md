# TODO

## Spunti da VoiceStudio (analisi 2026-10-10)

Repo: https://github.com/debpalash/VoiceStudio — **AGPL-3.0**: prendere idee, non copiare codice.

Overlap con qaptar limitato alla trascrizione post-registrazione (la loro capture è solo dettatura da microfono, niente audio di sistema).

### 1. Ripetizioni tra chunk di trascrizione (priorità alta)

Parakeet unisce i blocchi con il [taglio al centro della sovrapposizione](core/src/transcription/domain/merge_chunks.rs); Cohere taglia i blocchi in una pausa, senza sovrapposizione, come la sua trascrizione dei file lunghi.

- [x] Verificare il merge con timestamp su WAV parlati e applicare il taglio al punto medio dell’overlap.
- [x] Verificare sul parlato le giunzioni senza timestamp, includendo frase continua, pausa e ripetizione intenzionale.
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

## Build Windows con transcribe.cpp (2026-12-06)

La build Windows non è ancora stata avviata su Windows. [Build Windows](.github/workflows/build-windows.yml) · [Motore](core/src/transcription/infrastructure/transcribe_cpp_engine/mod.rs)

- I workflow partono da GitHub Actions? Serve un primo avvio manuale di Alpha: controlli su macOS e Windows, compilazione con Vulkan, pubblicazione della pre-release `alpha`.
- Su Windows, lo zip si avvia e trascrive? Serve una prova con GPU Vulkan e una su un computer o una VM senza driver Vulkan, leggendo nel log `Modello pronto su …` e confrontando i tempi con la CPU.
- La cattura per app si apre già nel formato del WAV con `AUTOCONVERTPCM`, come nell'esempio Microsoft ApplicationLoopback; audio di sistema e microfono si aprono nel formato del dispositivo e li converte Qaptar. Funziona su Windows? Serve una prova con audio di sistema e con cattura per app, entrambe con il microfono acceso, anche con un microfono a più canali o un'uscita 5.1, che prima interrompevano la registrazione. La cattura per app non riprova più sull'uscita per le comunicazioni quando l'audio arriva tutto a zero: se registra silenzio, la causa va cercata qui. [Apertura dei flussi](core/src/recording/infrastructure/windows/capture/wasapi/recording/client_init.rs)
- Windows apre i WAV oltre 4 GiB, che Qaptar scrive come RF64? La pagina Microsoft dei formati di Media Foundation non nomina RF64. Serve aprire con le app di sistema un RF64 scritto da Qaptar, ad esempio una registrazione Studio oltre 3 h 06 min. [Intestazione WAV](core/src/shared/wav/header.rs)
- Lo zip deve includere le licenze delle dipendenze (ggml, transcribe.cpp, crate Rust)? Serve decidere se generarle in CI, per esempio con `cargo-about`.

## Valutazioni correlate (2026-10-10)

- **Whistle** — https://huggingface.co/Cactus-Compute/whistle. Scartato: FLEURS ~21 WER vs ~11–13 di Parakeet. Da riconsiderare solo per un'eventuale anteprima live durante la registrazione.
