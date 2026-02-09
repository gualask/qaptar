# qaptar – Project Document

## Overview
**qaptar** is a lightweight desktop tray app built with **Tauri + Rust** that records audio in the background and writes it to disk as high-quality **WAV**.

The primary goal is to generate audio files optimized for downstream transcription workflows (e.g. Whisper), while minimizing CPU usage and user interaction.

Future work (planned): add **local transcription** (batch WAV → text/segments) as a separate feature slice inside the same Tauri app. See `plan.md` for the implementation plan and technical notes.

## Platform Scope (v1)
qaptar aims for a consistent user experience across OSes, while using OS-specific audio backends.

- **Windows (v1):** system-mix capture + per-app output capture (best-effort per process/instance) + optional mic gating on per-app targets.
- **Linux (v1):** planned system-mix capture (not implemented yet; current non-Windows backend is a dev tone generator).
- **macOS (v1):** planned system-mix capture (not implemented yet; current non-Windows backend is a dev tone generator).

The architecture must allow adding per-app backends for Linux/macOS later **without refactoring** the product/core layer (only by implementing and wiring a new backend).

---

## Technology Stack (v1)
- **Backend:** Rust (audio pipeline + OS integration)
- **Desktop shell:** Tauri (tray, window, config UI, packaging)
- **Windows audio:** Windows Core Audio (WASAPI + Audio Session APIs) for per-app output and mic-in-use detection where feasible
- **Linux/macOS audio (v1):** planned system-mix capture via OS-appropriate APIs (backend-specific)
- **Audio pipeline:** mix + resample + WAV writer behind stable interfaces
- **Config persistence:** per-user app data directory (resolved via Tauri), JSON

---

## Core Functionality

### Capture Targets
qaptar exposes capture targets at the product level:
- **System Mix**
- **Application (Windows v1)**: select a running app instance (by window / PID identity, backend-defined)

Backends report capabilities; if a target is not supported on the current OS, the UI must disable it or offer a clear fallback (e.g., “System Mix only on this OS (for now)”).

### Microphone Mixing
- Optional mic inclusion modes:
  - **Off**
  - **On**
  - **Auto** (gated)
- **Auto (gated) behavior:** include microphone audio only while the selected app is “mic-in-use”.
  - v1 scope: **Windows per-app** target.
  - On **system-mix**, `auto` is treated as `on` (no reliable gating signal).

### Microphone Meter (UI feedback)
- While recording with mic enabled, the UI can show a lightweight mic level meter (Discord-style feedback).
- The backend emits periodic meter samples only when explicitly enabled (to avoid background overhead); the frontend enables it only when the window is focused.

### Application Selection
- The user selects an application instance from a list:
  - Display label preference: **window title** (if available), otherwise **process name + PID**.
  - Instances are shown separately when it makes sense (e.g., multiple windows).
- If the selected app terminates (Windows per-app), qaptar stops recording as a normal stop (best-effort WAV finalization) and returns to idle.

---

## Audio Output

### File Format
- **WAV** (v1), one file per recording session.

### Audio Profiles (v1)
To avoid exposing “weird” combinations early, audio options are exposed as **profiles** (templates), with no advanced per-field overrides.

- **Speech** (default)
  - `Mono`, `16 kHz`, `WAV PCM 16-bit`
- **Standard**
  - `Stereo`, `48 kHz`, `WAV PCM 16-bit`
- **Studio**
  - `Stereo`, `48 kHz`, `WAV float32`

qaptar is responsible for resampling/conversion as required (e.g., common device formats at 48 kHz → 16 kHz for transcription).

Indicative sizes (uncompressed WAV):
- Speech (16k/mono/pcm16): ~115 MB/hour
- Standard (48k/stereo/pcm16): ~691 MB/hour
- Studio (48k/stereo/float32): ~1.38 GB/hour

### File Naming & Location
- User-configurable output directory (created if missing).
- If output directory is unset, qaptar defaults to a temp folder (e.g. `temp/qaptar`).
- Current automatic file naming: `qaptar-{app|system}-{YYYYMMDD-HHMMSS}.wav` (timestamp suggested by the frontend in local time; backend generates one if missing/invalid; suffix `-2`, `-3`… on collisions).
- Includes capture target label (exe/app name or “system”), sanitized for Windows.

---

## Application UX

### Tray + Window
- qaptar runs primarily in the tray.
- A minimal window provides:
  - Capture target selection (system/app)
  - Profile selection
  - Output directory selection
  - Open output directory
  - Start / Stop recording
  - Session log viewer

### Application States
qaptar has exactly three states:
- **Idle:** configured, not recording
- **Recording:** actively capturing and writing WAV
- **Disabled / Error:** unrecoverable error or selected app unavailable

The tray icon reflects the current state.

---

## Architecture

### Design Goal: Stable Core + Pluggable Backends
The product layer depends on a stable, OS-agnostic “core” API. Audio capture is implemented behind per-OS backends selected at runtime (or compile-time via `cfg`), so adding new OS capabilities does not require refactoring UI/state logic.

### Current Repository Layout
- `src/`: React + Vite frontend (single-screen UI)
- `src-tauri/`: Rust backend (Tauri v2)
  - `src-tauri/src/domain/`: pure types (`AudioProfile`, `CaptureTarget`, `MicMode`, ...)
  - `src-tauri/src/features/recording/`: recording feature (service, use-cases, ports, DTO)
  - `src-tauri/src/shared/`: cross-cutting (settings, errors, paths, diagnostic)
  - `src-tauri/src/infrastructure/`: OS/IO implementations (Windows WASAPI/CoreAudio, WAV, DSP)
  - `src-tauri/src/interface/`: UI-facing surface (Tauri commands, events, tray)

### Backend Contract (Concept)
Backends must:
- report **capabilities** (e.g., per-app supported, mic gating supported)
- provide a **recording session** that can be started/stopped
- surface **structured events/logs** to the UI (errors, state transitions)

The core pipeline provides:
- resampling/conversion to the selected profile
- mixing with conservative headroom
- WAV writing and best-effort header finalization

---

## Error Handling
- No disruptive popups/notifications in v1.
- On error:
  - recording stops
  - state switches to **Disabled / Error**
- Errors are visible via:
  - tray icon state
  - GUI log view
- WAV reliability:
  - best-effort header finalization on stop
  - periodic header patching during recording (every ~20s) to reduce damage on crash/kill
  - an optional best-effort **WAV repair** command exists (`wav_repair_in_place`) to patch header sizes in-place

---

## Logging
- Minimal and session-scoped.
- Logged events:
  - recording start/stop
  - file creation path
  - basic format diagnostics (mix formats and conversion plan)
  - backend errors/capability limitations
- Log is kept in memory for the session and displayed read-only in the UI.
- Optional “log to file” mode may be added for troubleshooting.

---

## Persistence
Persisted between runs:
- output directory
- selected audio profile
- last selected capture target (if still valid)

On startup:
- qaptar always starts **not recording**.

---

## Non-Goals (Implicit)
- v1 focuses on capture and reliability; transcription is planned next (see `plan.md`).
- qaptar does not edit or post-process audio.
- qaptar focuses on capture and reliability only.

---

## Current Decisions
- **Tauri:** v2
- **Frontend:** React (Vite)
- **Windows Core Audio bindings:** start with **pure Rust** via `windows` (windows-rs); introduce a small C/C++ shim only if we hit hard limitations or unacceptable complexity.
- **Profiles (IDs):** `speech`, `standard`, `studio` (no backward-compat guarantees for renamed IDs).
- **Tauri command args:** follow Tauri defaults (camelCase keys when invoking from the frontend; no `rename_all` workaround).
