# Repository guidelines

- Verify a change with `cargo fmt --all`, `cargo test --locked` and `cargo xwin check --locked --target x86_64-pc-windows-msvc`, all from the repository root. Windows is the primary platform, and a macOS build does not compile the `#[cfg(windows)]` code. A plain `cargo check` for that target fails on macOS because `ring` needs the MSVC headers that `cargo-xwin` provides.
- If the `ort-sys` build script panics with `NotFound` during the Windows check, create `target/x86_64-pc-windows-msvc/debug/build/examples` and `target/x86_64-pc-windows-msvc/debug/build/deps`. `ort-sys` 2.0.0-rc.12 expects the older Cargo target layout when it links the DirectML DLLs.
- The Windows capture path cannot run on macOS: ask the user to test changes to it on Windows. On macOS, exercise the real capture path with `record_probe`, as described in [docs/logging.md](docs/logging.md). Without the System Audio Recording permission CoreAudio records silence instead of failing.
- Keep capability rules (job lifecycle, stop timeout, input validation, checkpoint handling) in the `qaptar-core` services, not in `src-rune`. The Tauri to Rune migration had to rewrite the rules that lived in the shell.
- Choose platform adapters in `core/src/wiring.rs` and keep platform `#[cfg]` inside infrastructure code, never in domain or service code.
- Features and ports return `AppResult`/`AppError`; `anyhow` stays inside infrastructure. Text shown to the user is Italian and is written in `src-rune`, mapped from typed errors and events; core messages stay English for logs.
- Preserve the profile identifier `com.andrea.qaptar`, the `config.json` keys and checkpoint compatibility. Checkpoints are located by `compute_run_state_path`, a hash of the canonical WAV path, so changing that path id orphans existing runs. Use `QAPTAR_PROFILE_DIR` for isolated desktop checks.
- Put Rust unit tests next to the implementation, and add tests for any change to DSP or WAV invariants.
- `docs/` still describes the earlier Tauri, Windows-first layout: trust the code where they disagree.
- Git write operations require explicit user authorization. Use Conventional Commits, without `Co-Authored-By` trailers.
