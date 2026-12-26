# Qaptar

Qaptar è un’app desktop nativa in Rust e Rune per Windows e macOS. Registra l’audio di sistema o di una singola app con microfono opzionale e salva WAV in tre profili. Trascrive i WAV in locale con Cohere Transcribe 2, nella variante 2.0 o nano, tramite [transcribe.cpp](https://github.com/handy-computer/transcribe.cpp), conserva i checkpoint tra gli avvii e permette di riprendere una trascrizione, ritentando i blocchi non riusciti, ed esportare il TXT.

In modalità Auto, su macOS Qaptar include il microfono quando l’app scelta usa un ingresso audio. Su Windows controlla le sessioni dell’app sul microfono predefinito. Se il controllo Windows fallisce o resta bloccato per due secondi, Qaptar include il microfono per evitare di perdere la voce. Windows è la piattaforma principale e permette anche di scegliere il dispositivo di uscita.

## Avvio

- Sviluppo: `cargo run --locked -p qaptar`
- Test del workspace: `cargo test --locked`
- Sonda di trascrizione: `cargo run --locked --release -p qaptar-core --example transcribe_probe -- riunione.wav testo.txt` ([dettagli](docs/logging.md#sonda-di-trascrizione-transcribe_probe))

Il profilo `com.andrea.qaptar` contiene preferenze e checkpoint. Per una prova isolata, imposta `QAPTAR_PROFILE_DIR` alla directory di una copia del profilo quando avvii l’eseguibile.

### Windows

Serve Rust con la toolchain MSVC (`x86_64-pc-windows-msvc`). Una build locale trascrive solo con la CPU.

Lo zip con l’eseguibile lo produce GitHub Actions ([build-windows.yml](.github/workflows/build-windows.yml)). Contiene `qaptar.exe`, le DLL di transcribe.cpp e il runtime Visual C++: si estrae e si avvia, senza installare nulla. Accanto ci sono la licenza di Qaptar e `THIRD-PARTY-LICENSES.html`, con le licenze del codice incluso, generato da [cargo-about](https://github.com/EmbarkStudios/cargo-about) secondo [about.toml](about.toml). Trascrive con la GPU tramite Vulkan quando il driver video lo offre, altrimenti con la CPU.

- **Release**: il push di un tag `v*` esegue i controlli e pubblica una release con lo zip e il suo SHA-256 ([release.yml](.github/workflows/release.yml)). Un tag con suffisso, come `v1.2.0-rc.1`, diventa una pre-release.
- **Alpha**: da Actions → Alpha → Run workflow, sul branch scelto. Lo zip sostituisce quello della pre-release `alpha`, il cui tag si sposta sul commit costruito ([alpha.yml](.github/workflows/alpha.yml)).

Nessun workflow parte al push di un branch.

### macOS

Servono macOS 14.2 o successivo, Rust e i Command Line Tools di Xcode. Su Apple Silicon la trascrizione usa la GPU tramite Metal.

- Bundle locale: `sh src-rune/bundle-macos.sh` produce `target/bundle/Qaptar.app`.
- Sonda di registrazione nativa: `cargo run --locked -p qaptar-core --example record_probe` con audio di sistema in riproduzione.

Per la cattura concedi a Qaptar il permesso di registrare l’audio di sistema. Il microfono richiede il suo permesso quando è attivo. [Diagnostica e permessi](docs/logging.md)

## Documentazione

- [Prodotto](PRODUCT.md)
- [Architettura](docs/architecture.md)
- [Roadmap](refactor.md)

## Licenza

Qaptar è distribuito con licenza [MIT](LICENSE).
