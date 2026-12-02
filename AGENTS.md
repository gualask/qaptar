# Repository guidelines

- Qaptar is the native Rune app in `src-rune/`. The Rust core is in `core/`. See `docs/architecture.md` for ownership and dependency rules.
- Build the local macOS app with `sh src-rune/bundle-macos.sh`. Run the workspace tests with `cargo test --locked` from the repository root.
- Features use `AppResult` and `AppError`. Keep `anyhow` inside infrastructure and map errors to UI text in the shell. Wiring assembles services across features.
- Keep platform-specific code behind its target configuration and under `core/src/infrastructure/<os>/`.
- Run `cargo fmt --all`. Put Rust unit tests alongside the implementation and add tests for changes to DSP or WAV invariants.
- Use `cargo run --locked -p qaptar-core --example record_probe` with audio playing to exercise the real macOS capture path. CoreAudio can return silence if the terminal lacks System Audio Recording permission. See `docs/logging.md`.
- Preserve the profile identifier `com.andrea.qaptar` and checkpoint compatibility. Use `QAPTAR_PROFILE_DIR` for isolated desktop checks.
- Git write operations require explicit user authorization. Use Conventional Commits when making commits.
