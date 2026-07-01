# Repository Guidelines

## Project Structure & Module Organization
- `src/`: React 19 + Vite frontend (single-screen UI).
  - `src/components/`: UI components (prefer small, focused files).
  - `src/types.ts`: shared UI types.
- `src-tauri/`: Rust backend (Tauri v2 commands + audio capture).
  - `src-tauri/src/domain/`: pure types (`AudioProfile`, `CaptureTarget`, etc.).
  - `src-tauri/src/application/`: long-lived services (`RecordingService`, `SettingsService`).
  - `src-tauri/src/infrastructure/`: OS/IO implementations (Windows WASAPI, WAV, DSP).
  - Windows WASAPI code lives under `src-tauri/src/infrastructure/windows/recording/wasapi/`.
- `docs/`: design/architecture notes (see `docs/architecture.md`).
- `assets/`: static assets.
- `OLD/`: archived Zig prototype (reference only; do not modify unless explicitly needed).

## Build, Test, and Development Commands
- Install deps: `pnpm install`
- Frontend build: `pnpm build` (Vite production build into `dist/`)
- Tauri dev (native host only): `pnpm tauri dev`
- Browser-only UI dev (audit Playwright senza Tauri): `pnpm dev` → `http://localhost:1420/?dev=runtime-app`. Il browser bridge mocka tutti i comandi/eventi Tauri. Vedi `docs/dev_browser_mode.md`.
- Tauri build (native host): `pnpm tauri build`
- Rust tests: `cargo test` (run in `src-tauri/`)
- Cross-build Windows from Linux (WSL):  
  `pnpm tauri build --runner cargo-xwin --target x86_64-pc-windows-msvc`

## Coding Style & Naming Conventions
- Prefer **SRP/DRY/YAGNI**: avoid “god files”; split by responsibility early.
- TypeScript/React: components in `PascalCase` (e.g. `WindowsPerAppSelector.tsx`), hooks/state kept close to the component that owns them.
- Rust: modules and files in `snake_case`; keep Windows-only code behind `#[cfg(windows)]`.
- Formatting: use `rustfmt` for Rust; keep TS/TSX consistent with existing style (small components, minimal inline logic).

## Testing Guidelines
- Rust unit tests live alongside modules (currently WAV writer tests). Add tests when changing DSP/WAV invariants.
- No JS test runner is configured; prefer small, testable helpers and rely on `pnpm build` for sanity.

## Commit & Pull Request Guidelines
- This workspace snapshot does not include `.git`; use **Conventional Commits** (e.g. `feat:`, `fix:`, `refactor:`).
- PRs: describe user-facing behavior changes, include Windows-specific notes (WSL/cross-build caveats), and attach screenshots for UI changes.
- Agent rule: use git write operations only when explicitly requested by the user; otherwise keep `git` read-only (`git status`, `git log`, `git diff`, `git show`, `git blame`).

## Configuration Tips
- Settings persist to Tauri `app_config_dir` as `config.json` (output dir, profile, capture target, mic mode).
