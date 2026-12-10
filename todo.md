# TODO

## Spunti da VoiceStudio (analisi 2026-10-10)

Repo: https://github.com/debpalash/VoiceStudio — **AGPL-3.0**: prendere idee, non copiare codice.

Overlap con qaptar limitato alla trascrizione post-registrazione (la loro capture è solo dettatura da microfono, niente audio di sistema).

### 1. Ripetizioni tra chunk di trascrizione (priorità alta)

I blocchi si tagliano in una pausa, senza sovrapposizione, come la trascrizione dei file lunghi di Cohere, e i testi [si accostano](core/src/transcription/domain/merge_chunks.rs); l'unione con i tempi delle parole è uscita con Parakeet il 2026-12-10.

- [x] Verificare il merge con timestamp su WAV parlati e applicare il taglio al punto medio dell’overlap.
- [x] Verificare sul parlato le giunzioni senza timestamp, includendo frase continua, pausa e ripetizione intenzionale.
- [x] Usare gli indici temporali dei token per costruire e conservare i tempi delle parole anche quando l’utente richiede solo testo. Usarli per il merge e riservare `return_timestamps` alla presentazione. Preservare il testo delle trascrizioni già salvate senza tempi. [Unione dei chunk](core/src/transcription/domain/merge_chunks.rs)

### 2. Diarizzazione (se/quando la si aggiunge)
Pattern in `backend/services/segmentation.py:608-860`:
1. turni `(start, end, speaker)` dal diarizzatore;
2. speaker per **parola** = massimo overlap, fallback sul turno che contiene il punto medio;
3. fill avanti/indietro delle parole scoperte + smoothing dei salti di una sola parola;
4. re-split dei segmenti al cambio speaker (segmenti mono-speaker invariati).

Logica pura, adatta a `domain/` in Rust con unit test.

Runtime: VoiceStudio usa audio.cpp **via CLI come subprocess** (`backend/services/diarization_native.py`), con Sortformer **v1** 4spk Q8_0, pubblico su HF `audio-cpp/audio.cpp-gguf`. Il loro limite è 120 s (`MAX_V1_AUDIO_SECONDS`). Letto il 2026-12-10 sulle card NVIDIA: la v1 è CC-BY-NC-4.0, lavora solo a file intero e dichiara un limite di circa 12 minuti su una GPU da 48 GB; la v2.1 è sotto NVIDIA Open Model License, che ne consente la ridistribuzione. Le prove con il diarizzatore della crate sono [più sotto](#trascrizione).

## Build Windows con transcribe.cpp (2026-12-06)

La build Windows passa su GitHub Actions ed è pubblicata nella pre-release `alpha`; non è ancora stata avviata su Windows. [Build Windows](.github/workflows/build-windows.yml) · [Motore](core/src/transcription/infrastructure/transcribe_cpp_engine/mod.rs)

- [x] Al primo Alpha, verificare che lo zip contenga `LICENSE` e `THIRD-PARTY-LICENSES.html` — fatto quando: entrambi sono nello zip e la pagina elenca le licenze ([Build Windows](.github/workflows/build-windows.yml), [about.toml](about.toml))
- [x] Passare a Cohere Transcribe 2.0 e 2.0 nano con il rilevatore del parlato Silero, togliendo Cohere 03-2026, Parakeet e l'unione con i tempi delle parole — fatto quando: su macOS `transcribe_probe` trascrive con Accurato e con Veloce e salta i blocchi senza parlato, e passano `cargo fmt`, clippy, i test e clippy per Windows ([Catalogo](core/src/transcription/domain/model_catalog.rs))
- [ ] Provare su Windows la build con `transcribe-cpp` 0.6.0 e Cohere Transcribe 2.0 al posto di Cohere 03-2026 — fatto quando: una registrazione si trascrive per intero sia con Vulkan sia con la sola CPU, e il log riporta `Modello pronto su …` in entrambi i casi ([Catalogo](core/src/transcription/domain/model_catalog.rs))
- [ ] Provare su Windows Cohere 2.0 nano e il rilevatore del parlato Silero — fatto quando: con il modello Veloce una registrazione si trascrive per intero con Vulkan e con la sola CPU, e un silenzio più lungo di un blocco compare nel log come «Blocco n/m senza parlato: saltato» ([Motore](core/src/transcription/infrastructure/transcribe_cpp_engine/mod.rs))
- Su Windows, lo zip si avvia e trascrive? Serve una prova con GPU Vulkan e una su un computer o una VM senza driver Vulkan, leggendo nel log `Modello pronto su …` e confrontando i tempi con la CPU.
- La cattura per app si apre già nel formato del WAV con `AUTOCONVERTPCM`, come nell'esempio Microsoft ApplicationLoopback; audio di sistema e microfono si aprono nel formato del dispositivo e li converte Qaptar. Funziona su Windows? Serve una prova con audio di sistema e con cattura per app, entrambe con il microfono acceso, anche con un microfono a più canali o un'uscita 5.1, che prima interrompevano la registrazione. La cattura per app non riprova più sull'uscita per le comunicazioni quando l'audio arriva tutto a zero: se registra silenzio, la causa va cercata qui. [Apertura dei flussi](core/src/recording/infrastructure/windows/capture/wasapi/recording/client_init.rs)
- Windows apre i WAV oltre 4 GiB, che Qaptar scrive come RF64? La pagina Microsoft dei formati di Media Foundation non nomina RF64. Serve aprire con le app di sistema un RF64 scritto da Qaptar, ad esempio una registrazione Studio oltre 3 h 06 min. [Intestazione WAV](core/src/shared/wav/header.rs)

## Valutazioni correlate (2026-10-10)

- **Whistle** — https://huggingface.co/Cactus-Compute/whistle. Scartato: FLEURS ~21 WER vs ~11–13 di Parakeet. Da riconsiderare solo per un'eventuale anteprima live durante la registrazione.

## Revisione del codice e confronto con app simili (2026-12-09)

Attività decise, con la casella, e rilievi non ancora decisi. Ogni prova dice da dove viene: **riprodotto**, eseguito su macOS con `transcribe_probe` o con una misura; **codice**, letto e non eseguibile su macOS; **ricerca**, letto nei sorgenti o nella documentazione di altri progetti e non riverificato. Sonda, script e riunioni simulate delle misure del 2026-12-10 sono in `.local/prove-2026-12-10/`.

### Trascrizione

- [x] Far ascoltare al rilevatore del parlato ogni blocco a −20 dBFS RMS, lasciando al modello l'audio registrato — fatto quando: su macOS `transcribe_probe` non salta più i blocchi con parole della copia della riunione con riverbero forte e livello basso, e la riunione pulita dà lo stesso testo di prima ([Livello del rilevatore](core/src/transcription/domain/detector_level.rs))
- [x] Dividere in due un blocco che il motore tronca e ritrascrivere le metà; se una metà tronca ancora, tenerne il testo parziale con un avviso — fatto quando: su macOS `transcribe_probe` con il modello Veloce trascrive senza fermarsi il parlato sintetico accelerato 2,2 volte, e quello accelerato 3 volte finisce con il testo parziale e un avviso (`.local/prove-2026-12-10/trunc/`, [Blocchi al motore](core/src/transcription/application/service/chunk_runner.rs), [Motore](core/src/transcription/infrastructure/transcribe_cpp_engine/mod.rs))
- [x] Tagliare dal testo di una metà ancora troncata ciò che il modello ha cominciato a ripetere, tenendone la prima copia — fatto quando: su macOS `transcribe_probe` con il modello Veloce, sul parlato sintetico accelerato 3 volte, tiene di ogni metà il testo fino alla prima copia del suo primo loop, e a 2,2 e 2,6 volte dà lo stesso testo di prima (`.local/prove-2026-12-10/trunc/`, [Filtro dei testi](core/src/transcription/domain/transcript_filters.rs))
- Il rilevatore a livello normalizzato regge una registrazione vera di una persona lontana dal microfono?
  - Riprodotto il 2026-12-10 con `transcribe_probe`, su copie simulate della riunione vera: con riverbero forte e livello basso (RT60 0,8 s, suono diretto 8 dB sotto il riverbero, −30 dB, SNR 15) i blocchi saltati passano da 10 a 1 su 38, quello rimasto senza parole, e la differenza dal testo pulito dal 34,3% al 16,2%; con il livello abbassato di 60 dB da 11 a 0 su 39. La riunione pulita dà lo stesso testo.
  - Riprodotto il 2026-12-10 su 50 tipi di rumore reale (ESC-50, 30 s per tipo): abbassati di 30 dB, il rilevatore sente parlato in 5 tipi che prima saltava (cane, insetti, risate, starnuti, colpi alla porta), come già faceva in 4 a livello pieno; i due modelli non ci scrivono nulla, e il blocco riceve l'avviso di trascrizione vuota al posto di «saltato».
  - Serve una registrazione vera di una persona lontana dal microfono in una stanza.
- Controlli sul testo che non dipendono dal motore, al posto del filtro della sola punteggiatura?
  - Ricerca: Anarlog confronta per ogni blocco i secondi di parlato rilevati con il testo prodotto (`transcribe-core/src/coverage.rs`); Meetily scarta l'uscita sopra un rapporto di ripetizione di 0,7 (`whisper_engine/whisper_engine.rs`).
  - Riprodotto il 2026-12-10 con il rilevatore a livello normalizzato: ogni blocco ha da 1,8 a 3,3 parole per secondo di parlato rilevato sulla riunione vera, mediana 2,6, e da 2,0 a 7,3 sulla copia con riverbero forte e livello basso; su questa e sulla copia abbassata di 60 dB un blocco con parlato rilevato resta senza parole.
  - Riprodotto il 2026-12-10: su audio senza parlato il 2.0 non scrive nulla; il nano scrive in loop, da 272 a 506 parole per blocco, sugli zeri digitali, anche con dentro un solo campione o un clic. Il rilevatore salta quei blocchi.
  - Riprodotto il 2026-12-10 con `transcribe_probe` e il modello Veloce: sul parlato sintetico accelerato 3 volte le due metà ancora troncate portano 668 parole contro le 438 lette, con loop e frammenti fino al tetto; tagliate alla prima copia del primo loop ne restano 208. Il taglio vale solo per il testo che il motore tronca: un testo intero che si ripete resta com'è. Codice: Cohere 2 non ferma le ripetizioni, e una decodifica in loop finisce troncata al tetto di 512 token (`arch/cohere_v2/model.cpp` in transcribe.cpp).
  - Il rilevatore del parlato ora c'è e dice solo se un blocco ha parlato: serve decidere se usarne anche i secondi di parlato per questo confronto.
- Diarizzazione con `DiarizeSession` della stessa crate, invece di audio.cpp come sottoprocesso?
  - Codice: la 0.6.0 collegata ha Sortformer e Nemotron-3-Diarization. Ricerca: Nemotron-3-Diarization distingue 8 parlanti, GGUF Q8_0 da 109 MB, licenza OpenMDW-1.1; il GGUF pubblicato da audio.cpp è Sortformer v1, CC-BY-NC-4.0. Vibe assegna ogni parola al turno che la copre di più, altrimenti al più vicino entro 1,5 s (`server/crates/vibe-server/src/server/speakers.rs`).
  - Ricerca del 2026-12-10, sui testi delle licenze. OpenMDW-1.1 consente uso commerciale e ridistribuzione, anche dei pesi convertiti, e non pone vincoli sull'uscita del modello; chi distribuisce i pesi allega la licenza e gli avvisi di origine; i diritti cessano per chi fa causa per brevetti o copyright sul modello. Sortformer v2.1 è sotto NVIDIA Open Model License: uso commerciale e ridistribuzione consentiti, con manleva a NVIDIA e aggiornamento unilaterale della licenza; distingue 4 parlanti e la sua card lo dice non adatto all'audio non inglese. Nessun dato pubblicato sull'italiano per nessuno dei due.
  - Riprodotto il 2026-12-10 con Nemotron-3 Q8_0 su tre riunioni simulate con letture italiane di Multilingual LibriSpeech, a turni noti: con 3 parlanti nessuna confusione; con 5 il 4,3% del parlato va al parlante sbagliato e compare un sesto parlante che non c'è; con 8 il 3,0%. I turni sotto i 3 s vanno al parlante giusto 55 volte su 75. La riunione a 8 parlanti ripetuta fino a 3 ore: 8 parlanti, 5,0%. 20 minuti in 7 s su Metal e in 46 s sulla CPU con 4 thread.
  - Riprodotto il 2026-12-10: `DiarizeSession::run` sull'audio intero occupa 1,7 GB per 1 ora e 4,6 GB per 3 ore; lo stesso audio dato a `stream` dieci secondi alla volta dà gli stessi turni con 0,9 GB per 3 ore, di cui circa 0,7 GB sono l'audio che la sonda tiene in memoria.
  - Riprodotto il 2026-12-10 sulla riunione vera di 20,5 minuti: 3 parlanti, con 567, 360 e 211 s di parlato, 347 turni di cui 118 sotto il secondo; Metal e CPU danno gli stessi parlanti per il 99,8% del tempo. I parlanti erano tre.
  - Serve una prova su una riunione vera a turni noti; i tempi delle parole li dà Cohere 2, ma Qaptar oggi non li chiede.
- Uscita con i tempi: paragrafi, SRT, VTT, Markdown?
  - Codice: il testo finale è un paragrafo unico. [Unione dei chunk](core/src/transcription/domain/merge_chunks.rs)
  - Ricerca: Vibe e Buzz vanno a capo a 2 s di pausa, Vibe anche a 600 caratteri (`desktop/src/lib/transcript-grouping.ts`); Vibe esporta txt, md, html, docx, pdf, srt, vtt, csv e json.
  - Serve decidere quali formati servono e se i tempi tornano nell'uscita, tolti il 2026-12-06.
- File non WAV in ingresso (m4a, mp3, mp4, flac)?
  - Ricerca: Handy, Meetily e Anarlog decodificano con Symphonia, senza binari esterni (`src-tauri/src/audio_toolkit/audio/decode.rs` in Handy).
- Scaricare il modello dalla memoria dopo un periodo di inattività?
  - Riprodotto: caricato, Cohere 03-2026 tiene 1,56 GB di pesi e circa 430 MB di buffer di calcolo su Metal, fino alla chiusura o al rilascio a mano. Ricerca: Handy lo scarica dopo 5 minuti per impostazione predefinita (`src-tauri/src/settings.rs`).
- Motore in un processo separato, con ripiego sulla CPU se la GPU fallisce?
  - Codice: motore e registrazione stanno nello stesso processo, quindi un crash del driver video chiuderebbe anche una registrazione in corso. Ricerca: Handy esegue il motore in un processo figlio e lo riavvia solo CPU dopo un errore della GPU (`src-tauri/src/engine_supervisor/`).
- Anteprima live durante la registrazione con un modello streaming dello stesso motore, al posto di Whistle?
  - Ricerca: `nemotron-labs-unified-asr-0.6b` copre 25 lingue tra cui l'italiano, FLEURS italiano 3,28%, licenza OpenMDW-1.1.
  - Ricerca del 2026-12-10: il 3,28% è la misura di transcribe.cpp sul GGUF Q8_0 a file intero; NVIDIA dichiara 2,30% a file intero e 2,98% con 1,12 s di latenza. Lo streaming ricalcola il contesto a sinistra a ogni passo. Il GGUF Q8_0 pesa 740 MB.
- Riassunto locale della trascrizione?
  - Ricerca: Vibe e Meetily usano Ollama, dividendo il testo per stare nel contesto e riassumendo di nuovo i riassunti.

### Efficienza

Misure su Apple Silicon con Metal.

- [ ] Resampling a rapporto fisso con interpolazione `Nearest` e `oversampling_factor` multiplo del numeratore del rapporto, 128 per i rapporti interi — fatto quando: da 48, 96, 32 e 8 a 16 kHz l'uscita è identica bit per bit a quella di oggi, e da 44,1 a 16 kHz e tra 44,1 e 48 kHz differisce da `Cubic` sulla stessa tabella per meno di −100 dB (`.local/prove-2026-12-10/lab/src/resample.rs`, [Resampler](core/src/shared/audio/dsp/resampler.rs))
- Audio intero in memoria (230 MB per ora) e ridecodificato per intero a ogni ripresa: leggere dal WAV un blocco alla volta?
  - Ricerca: tra le app guardate solo noScribe decodifica a pacchetti.

### Registrazione

- Il «soft limiter conservativo» dei profili PCM16 alza e distorce tutto il segnale: renderlo lineare sotto soglia?
  - Riprodotto con un calcolo sulla curva, non all'ascolto: +6,2 dB sui segnali bassi, distorsione armonica dell'1,9% a −12 dBFS e del 6,5% a −6 dBFS. Il profilo Studio non ci passa. [Quantizzazione](core/src/shared/audio/dsp/quantize.rs)
- Cambio o scomparsa del dispositivo di uscita durante la registrazione: riaprire il flusso senza chiudere il file?
  - Codice: su Windows l'endpoint si risolve una volta all'avvio e un errore del flusso chiude la registrazione; su macOS il tap è legato all'UID del dispositivo iniziale. [Mix di sistema su Windows](core/src/recording/infrastructure/windows/capture/system_mix.rs) · [Tap su macOS](core/src/recording/infrastructure/macos/core_audio_tap.rs)
  - Ricerca: OBS riparte su `OnDefaultDeviceChanged` e riprova ogni 3 s dopo `AUDCLNT_E_DEVICE_INVALIDATED` (`plugins/win-wasapi/win-wasapi.cpp`); Screenpipe, Anarlog e Meetily riaprono a loro volta.
  - Serve una prova su Windows e una su macOS cambiando uscita a registrazione avviata; su macOS serve un secondo dispositivo di uscita.
- Thread di cattura Windows senza margine: priorità MMCSS, scrittura su disco e sonda delle sessioni fuori dal thread, conteggio dei buchi?
  - Codice: buffer WASAPI minimo (`hnsBufferDuration` 0), nessuna priorità, scrittura del WAV e, in modo Auto, enumerazione COM delle sessioni ogni 250 ms sullo stesso thread; `AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY` non viene letto. [Apertura dei flussi](core/src/recording/infrastructure/windows/capture/wasapi/recording/client_init.rs) · [Lettura dei pacchetti](core/src/recording/infrastructure/windows/capture/wasapi/capture_reader.rs) · [Sonda del microfono](core/src/recording/infrastructure/windows/capture/wasapi/recording/with_mic/mic_input.rs)
  - Ricerca: OBS registra il thread con MMCSS «Audio».
  - Serve una prova su Windows sotto carico, leggendo nel log quanti buchi arrivano.
- Mix di sistema senza microfono: le pause di riproduzione spariscono dal file?
  - Ricerca: la documentazione Microsoft dice che il loopback non consegna dati quando nulla suona; OBS scrive un buffer di zeri su un client di riproduzione prima di avviare il loopback.
  - Serve una prova su Windows: registrare un minuto con venti secondi di pausa e confrontare la durata del WAV.
- Microfono e sistema su canali separati, per distinguere «io» dagli altri senza un modello?
  - Ricerca: Anarlog salva uno stereo con il microfono a sinistra e il sistema a destra, e toglie dal testo le parole del microfono che ripetono l'altro canale (`listener-core/src/actors/recorder/chunks.rs`, `listener2-core/src/batch/bleed.rs`); Granola, Scriberr e MacWhisper etichettano per traccia.
- Cattura per app su macOS con lo stesso process tap?
  - Ricerca: AudioCap usa `CATapDescription(stereoMixdownOfProcesses:)` con i PID dell'app (`AudioCap/ProcessTap/ProcessTap.swift`); Anarlog aggiunge i processi helper e ricostruisce il tap quando cambiano.
- Avviso «il lato sistema è muto» durante la registrazione, e seguire l'uscita che ha una sessione attiva di un'altra app?
  - Ricerca: Screenpipe confronta il picco dell'endpoint e le sessioni attive con il livello catturato (`audio_manager/windows_output_follow.rs`); Anarlog segue l'endpoint con una sessione attiva di un altro processo (`crates/audio-actual/src/speaker/windows.rs`).
- Cattura per app su Windows: risalire al processo radice dell'app e accorgersi quando esce?
  - Ricerca: Screenpipe risale dal PID alla radice fermandosi a `explorer.exe` e simili, e sorveglia l'uscita con `OpenProcess(PROCESS_SYNCHRONIZE)` (`crates/screenpipe-audio/src/core/process_tap/windows.rs`); OBS accetta il process loopback dalla build 19041.
- Tap macOS: ricostruirlo quando cambiano formato o frequenza?
  - Ricerca: Screenpipe ascolta formato e frequenza del tap e lo ricostruisce, altrimenti l'audio esce alla velocità sbagliata; usa un aggregato con il solo tap e chiede macOS 14.4 (`core/process_tap/macos.rs`).
- Archivio compresso o a segmenti per le registrazioni lunghe?
  - Ricerca: Anarlog scrive segmenti da 60 s con `fsync` e li recupera all'avvio, Meetily e Screenpipe segmenti AAC; nessuna delle app guardate conserva WAV.
- Rilevare la riunione dal microfono in uso e fermarsi da soli?
  - Ricerca: Anarlog considera riunione un'app che usa il microfono da 15 s, con 10 minuti di pausa tra un avviso e l'altro (`apps/desktop-gpui/src/meeting/automation/detect.rs`); Granola si ferma al rilascio del microfono o dopo 10 minuti senza parlato.
