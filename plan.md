# qaptar – Trascrizione locale (Whisper ONNX via ORT): piano / specifica

Questo documento è un **living doc**: raccoglie decisioni architetturali, invarianti e dettagli operativi per la trascrizione locale “Whisper-like” con:
- **ONNX Runtime** (`ort`) per inferenza locale
- **`hf-hub`** per download modelli usando la **cache di sistema** (default `Cache::from_env`)

Obiettivo di prodotto: la trascrizione è “come un’app separata” dentro qaptar:
- l’utente seleziona un **WAV**
- avvia esplicitamente la trascrizione
- qaptar gestisce **chunking + resume/redo** via un run-state JSON interno

Nota importante: il **run-state JSON è interno** (serve a qaptar per resume/redo/debug). L’utente non deve “esportarlo”.

---

## 1) Scope (v1) / Non-goals

In scope (v1):
- Trascrizione **batch** da file **WAV**.
- Windows-first: baseline **CPU**, con **DirectML best-effort** e fallback CPU.
- Chunking 30s + overlap + ricomposizione risultato.
- Progress, log UI e cancellazione **cooperativa** (senza kill forzati).
- Persistenza run-state incrementale e **atomic write** (no corruzione file).
- Resume/redo **a livello chunk** con override parziali (JSON merge patch).

Non-goals (v1):
- Realtime transcription / streaming audio IPC.
- Export SRT/VTT o altri formati “sottotitoli”.
- VAD (voice activity detection) (defer: v2, vedi sezione “Future”).
- Diarization / speaker separation / post-processing avanzato.

---

## 2) Layout e responsabilità (low-ceremony vertical slice)

Backend (Rust, `src-tauri/src/`):
- `features/transcription/`: orchestrazione e logica prodotto della trascrizione
  - `domain/`: tipi puri (run-state, transcript/segment, opzioni)
  - `ports/`: contratti (engine inferenza, model resolver)
  - `service/`: `TranscriptionService` (job lifecycle, stato, cancel, log buffer)
  - `usecases/`: chunking/merge/run-state IO atomico, WAV decode/resample
- `infrastructure/transcription/`: implementazioni concrete dei ports
  - ORT engine + tokenizer/timestamp parsing
  - `hf-hub` model resolver
- `interface/commands/transcription/`: boundary Tauri (commands) + wiring callbacks
- `shared/`: cross-cutting minimo (error, paths, logging, debug_log)

Principio: **cerimonia minima**. I ports esistono solo dove serve sostituibilità (engine, model resolver).

---

## 3) Modelli: download + cache (hf-hub)

Decisione: usare `hf-hub` con `Cache::from_env` per sfruttare la cache “di sistema”.

### 3.1 Input modello (UI)
In v1 l’utente può impostare:
- `model_repo_id` (default: `onnx-community/whisper-tiny-ONNX`)
- `model_revision` (opzionale; default `main`)
- `language` (opzionale; es. `it`, `en`; se vuoto = auto)
- `return_timestamps` (bool): abilita segmenti con timestamp (più lento)

### 3.2 Artefatti richiesti (pattern onnx-community)
Per il repo modello, risolviamo (con download se mancano):
- `onnx/encoder_model.onnx`
- `onnx/decoder_model.onnx`
- `config.json`
- `tokenizer.json`
- `tokenizer_config.json` (opzionale: best-effort)

### 3.3 Progress download (UI)
Durante download emettiamo eventi di progress per file (percentuale + sizes).

---

## 4) Audio input: WAV → mono 16kHz f32

In v1 l’input è un file WAV.

Pipeline:
1) decode WAV (canali variabili) → PCM float
2) downmix a mono
3) resample a **16 kHz**

Nota: i WAV generati da qaptar in profilo `speech` sono già 16k/mono/pcm16, ma manteniamo questo decode “preparatorio” per supportare anche WAV esterni.

---

## 5) Chunking e merge risultato

Parametri v1 (hard):
- `chunk_len_s = 30.0`
- `overlap_s = 3.0`
- `sample_rate = 16_000`

Regole:
- il chunk plan viene calcolato in samples e persistito nel run-state.
- la ricomposizione:
  - **senza timestamps**: concat testo per chunk (una riga per chunk, debug-friendly)
  - **con timestamps** (`return_timestamps=true`): merge segmenti applicando offset del chunk e tagliando overlap (cutoff basato su `overlap/2`)

---

## 6) Run-state JSON (resume/redo) – interno, source of truth

Il run-state è un file `.json` sotto:
- `app_config_dir/transcriptions/`

### 6.1 Naming e “identity” del run
Il `run_state_path` è deterministico e dipende da:
- `wav_path` (stringa path)
- `wav` metadata: size + mtime
- `options` (canonical JSON, keys ordinate)

Questo evita collisioni e rende semplice capire “se esiste già un run” per quella combinazione.

### 6.2 Schema (v1)
Il JSON contiene:
- `schema_version`
- `created_unix_ms`
- `wav` ref (path + metadata base)
- `chunking` (sample_rate, chunk_len_s, overlap_s)
- `base_options` (opzioni scelte dall’utente per quel run)
  - include almeno: `model` (repo_id/revision), `language`, `return_timestamps` (e altre opzioni future)
- `chunks[]`:
  - `index`, `start_sample`, `len_samples`
  - `status`: `pending | done | error`
  - `options_override`: patch JSON per redo/resume
  - `options_used`: snapshot JSON delle opzioni effettive usate per quel chunk
  - `result` (Transcript per chunk: `text` + `segments?`)
  - `error` (string)

Decisione: **niente sezione “merged”** nel JSON.

### 6.3 Atomic write e robustezza
Tutte le scritture run-state sono “atomic-ish”:
- write su sibling `.tmp`
- rename con `.bak` fallback (per Windows)

Obiettivo: se crashi a metà, non corrompi il JSON e resume riparte dai `pending`.

---

## 7) Resume / Redo chunk (override parziali)

### 7.1 Motivazione
Serve poter:
- riprendere un run lungo senza ricominciare da capo (**resume**)
- rielaborare un chunk specifico cambiando solo 1–2 parametri (**redo**)

### 7.2 Semantica override
Gli override sono un **JSON merge patch** (RFC 7386-ish):
- se il patch è `null` → nessuna modifica
- se è un object → merge ricorsivo
- se un campo nel patch è `null` → quel campo viene rimosso

Policy v1:
- **resume**: override ammesso, applicato solo ai chunk `pending` (i chunk `done` restano immutati/coerenti con `options_used`).
- **redo**: override applicato al chunk selezionato; il chunk viene riportato a `pending` e ricalcolato.

UX desiderata:
- il run-state è il default per resume/redo; la UI può precompilare i parametri dal run-state e permettere di cambiare solo alcuni campi.

Nota: se in futuro introduciamo VAD “pre-chunk plan”, cambiare parametri VAD potrebbe cambiare il plan → non compatibile con resume “semplice”. In quel caso: redo o nuovo run.

---

## 8) Cancellazione (stop) – cooperativa e sicura

Non usiamo kill forzati.

Meccanismo:
- `cancel()` setta un flag atomico e la UI vede `cancel_requested=true` (“Cancelling…”).
- il worker controlla periodicamente `should_cancel` (prima/dopo l’inferenza decoder, e in loop token).
- quando lo stop è effettivamente osservato dal worker, marcata `Cancelled` senza corrompere file.

Invarianti:
- non marcare chunk “done” se la trascrizione è stata cancellata nel mezzo.
- `run_state.json` e `*.final.txt` devono rimanere validi/atomici.

---

## 9) Logging / diagnostica

Due canali:

1) **UI logs (in-memory)**:
- buffer limitato (bounded) a **1000** entry (drop oldest)
- usato per feedback utente e debug leggero

2) **Debug log su file (opzionale)**:
- se `debug=true`, scriviamo anche un file `.log` accanto al WAV (sessione)
- la sessione viene chiusa a fine trascrizione (Completed/Cancelled/Error) o quando debug viene disabilitato

---

## 10) API Tauri: commands + events (v1)

### 10.1 Commands
Core:
- `transcription_compute_run_state_path(args) -> String`
- `transcription_start(args) -> String` (run_state_path)
- `transcription_cancel() -> ()`
- `transcription_get_state() -> TranscriptionState`

Run-state:
- `transcription_get_run_state_summary({run_state_path}) -> summary`
- `transcription_resume({run_state_path, overrides, start_from_chunk?}) -> ()`
- `transcription_redo_chunk({run_state_path, chunk_index, overrides}) -> ()`

Runs store (maintenance):
- `transcription_list_runs({query?, limit?}) -> [runs]`
- `transcription_delete_run({run_state_path}) -> ()`
- `transcription_clean_old_runs({keep?}) -> deleted_count`

Logs:
- `transcription_get_logs() -> [LogEntry]`
- `transcription_clear_logs() -> ()`

Policy: **una trascrizione attiva alla volta** (no job queue).

### 10.2 Events
- `qaptar://transcription-state`
- `qaptar://transcription-progress`
- `qaptar://transcription-model-download`
- `qaptar://transcription-log`

Nota: lo stato `Completed` include il `Transcript` (testo + `segments?` se `return_timestamps=true`).

---

## 11) Output files (v1)

Generiamo:
- `run_state_path` (JSON interno; incrementale)
- `run_state_path` con estensione `final.txt` (es. `…abc.json` → `…abc.final.txt`) quando tutti i chunk sono `done`

Niente export SRT/VTT/JSON user-facing.

---

## 12) Hardening checklist (prima di dire “done”)

Smoketest manuale su Windows:
- download modelli (cache di sistema) + progress in UI
- trascrizione WAV corto e lungo (≥10min)
- cancel in fasi diverse (decode, download, inferenza)
- resume e redo chunk con override minimi
- delete run e clean old runs (keep=8)

---

## 13) Future (v2+): VAD e heuristics (defer)

### 13.1 VAD (voice activity detection) – obiettivo
Ridurre tempo di inferenza saltando silenzi.

Scelte possibili:
- **VAD pre-chunk plan**: calcoli speech ranges e chunkizzi solo parlato (più efficiente, più complesso).
- **VAD per-chunk**: chunking fisso, VAD decide “skip chunk” (più semplice, meno efficiente).

Persistenza (se VAD entra nel plan):
- parametri VAD devono entrare in `base_options` / override
- run-state deve poter ricordare “cosa è stato skippato e perché” (debug)

### 13.2 Spunti “anti-allucinazioni” (non v1)
Ispirazioni (faster-whisper) per retry/skip:
- `no_speech_threshold`
- `avg_logprob` threshold
- `compression_ratio_threshold`

Questi dati sono utili come telemetria per chunk, ma non sono necessari per l’MVP.
