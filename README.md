# Qaptar

Qaptar è un’app desktop nativa in Rust e Rune per Windows e macOS. Registra l’audio di sistema con microfono opzionale e salva WAV in tre profili. Trascrive i WAV in locale con Parakeet TDT, conserva i checkpoint tra gli avvii e permette di riprendere una trascrizione, rifare un blocco ed esportare il TXT.

Windows è la piattaforma principale: lì si registra il mix di sistema o una singola app, si sceglie il dispositivo di uscita e il microfono può seguire l’app (modo Auto). Su macOS si registra il mix di sistema.

## Avvio

- Sviluppo: `cargo run --locked -p qaptar`
- Test del workspace: `cargo test --locked`

Il profilo `com.andrea.qaptar` contiene preferenze e checkpoint. Per una prova isolata, imposta `QAPTAR_PROFILE_DIR` alla directory di una copia del profilo quando avvii l’eseguibile.

### Windows

Serve Rust con la toolchain MSVC (`x86_64-pc-windows-msvc`). La trascrizione usa DirectML quando è disponibile, altrimenti la CPU. Non c’è ancora uno script di pacchetto per Windows.

### macOS

Servono macOS 14.2 o successivo, Rust e i Command Line Tools di Xcode.

- Bundle locale: `sh src-rune/bundle-macos.sh` produce `target/bundle/Qaptar.app`.
- Sonda di registrazione nativa: `cargo run --locked -p qaptar-core --example record_probe` con audio di sistema in riproduzione.

Per la cattura concedi a Qaptar il permesso di registrare l’audio di sistema. Il microfono richiede il suo permesso quando è attivo. [Diagnostica e permessi](docs/logging.md)

## Documentazione

- [Prodotto](PRODUCT.md)
- [Architettura](docs/architecture.md)
- [Roadmap](refactor.md)
