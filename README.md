# Qaptar

Qaptar è un’app macOS nativa in Rust e Rune. Registra l’audio di sistema con microfono opzionale e salva WAV in tre profili. Trascrive i WAV in locale con Parakeet TDT, conserva i checkpoint tra gli avvii e permette di riprendere una trascrizione, rifare un blocco ed esportare il TXT.

## Avvio

Servono macOS 14.2 o successivo, Rust e i Command Line Tools di Xcode.

- Sviluppo: `cargo run --locked -p qaptar`
- Test del workspace: `cargo test --locked`
- Bundle locale: `sh src-rune/bundle-macos.sh` produce `target/bundle/Qaptar.app`.
- Sonda di registrazione nativa: `cargo run --locked -p qaptar-core --example record_probe` con audio di sistema in riproduzione.

Il bundle usa il profilo `com.andrea.qaptar` in Application Support, con le preferenze e i checkpoint già presenti. Per una prova isolata, imposta `QAPTAR_PROFILE_DIR` alla directory di una copia del profilo quando avvii l’eseguibile.

Per la cattura concedi a Qaptar il permesso di registrare l’audio di sistema. Il microfono richiede il suo permesso quando è attivo. [Diagnostica e permessi](docs/logging.md)

## Documentazione

- [Prodotto](PRODUCT.md)
- [Architettura](docs/architecture.md)
- [Roadmap](refactor.md)
