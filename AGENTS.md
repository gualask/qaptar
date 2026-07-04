# Repository Guidelines

## Structure
- `src/`: React 19 + Vite frontend, organized by feature.
  - `src/app/`: shell + app model; `src/features/`: UI slices (`recorder`, `settings`, `transcription`, `appSelection`); `src/shared/`: API clients (`src/shared/api/*`) and utilities; `src/infra/bridge/`: Tauri abstraction; `src/dev/`: mock browser bridge.
- `src-tauri/src/`: Rust backend (Tauri v2), vertical slices + minimal ports/adapters (see `docs/architecture.md`).
  - `features/`: slices (`recording`, `transcription`) with `service/`, `usecases/`, `ports/`, `dto/`.
  - `infrastructure/`: OS/IO adapters — WASAPI in `infrastructure/windows/recording/wasapi/`, macOS backend in `infrastructure/macos/`.
  - `shared/`: cross-cutting (settings, error, paths, diagnostics); `interface/`: Tauri commands, tray, wiring; `domain/`: pure types and DSP.
- `docs/`: architecture, logging, error handling, recording pipeline, dev browser mode.

## Commands
- Install: `pnpm install` (always pnpm, never npm/npx)
- Native dev: `pnpm tauri dev` · Build: `pnpm tauri build`
- Browser-only dev (UI without Tauri, mock bridge): `pnpm dev` → `http://localhost:1420/?dev=runtime-app` (see `docs/dev_browser_mode.md`)
- Frontend build/typecheck: `pnpm build` · Lint/format: `pnpm lint` / `pnpm format` (Biome)
- Rust tests: `cargo test` (in `src-tauri/`)

## Rules
- Every `#[tauri::command]` must also be listed in `src-tauri/permissions/default.toml`, otherwise "Command not found" at runtime.
- No file outside `src/infra/bridge/` and `src/dev/` imports from `@tauri-apps/*`: everything goes through the `bridge` (pattern in `src/shared/api/*.ts`).
- Rust features must not import another feature's internals; the only place that sees everything is the wiring in `interface/`.
- Error handling: `AppResult`/`AppError` in features/ports, `anyhow` only internal to infrastructure, string mapping only in `interface/` (see `docs/error_handling.md`).
- Platform-specific code behind `#[cfg(windows)]` / `#[cfg(target_os = "macos")]` and under `infrastructure/<os>/`.
- SRP/DRY/YAGNI: small, focused files; React components in `PascalCase`, Rust modules in `snake_case`; `rustfmt` for Rust.

## Testing
- Rust unit tests live alongside modules; add them when touching DSP/WAV invariants.
- No JS test runner: use `pnpm build` as a sanity check.
- macOS native smoke probe: `cargo run --example record_probe` (in `src-tauri/`, with audio playing) exercises the real `MacRecorder::record_to_wav` without the UI — use it to tell UI bugs from native ones and to diagnose the TCC pitfall (missing System Audio Recording permission ⇒ CoreAudio delivers silence, no error; in dev the grant goes to the terminal app). See `docs/logging.md`.

## Commit & PR
- Conventional Commits (`feat:`, `fix:`, `refactor:`).
- Git write operations only when explicitly requested by the user; otherwise keep git read-only.

## Config
- Settings persist to `config.json` in the Tauri `app_config_dir` (output dir, profile, capture target, mic mode).
