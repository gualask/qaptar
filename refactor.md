# Roadmap di Qaptar per macOS

Qaptar usa Rune come unica app del workspace Rust. L’identificatore del bundle resta `com.andrea.qaptar` per ritrovare configurazione, registrazioni e checkpoint. [Comandi di avvio e build](README.md#avvio)

## Conversione

| Area | Passaggio |
| --- | --- |
| App desktop | Interfaccia, tray, dialog di file e cartelle e build macOS in `src-rune/`. |
| Registrazione | Mix di sistema, microfono opzionale, profili WAV, livelli, timer e log diagnostico. |
| Trascrizione | Parakeet ONNX, checkpoint, ripresa, rifacimento dei blocchi, preferenze di sessione e salvataggio del TXT. |
| Manutenzione | Riparazione WAV, pulizia dei lavori, ripristino delle impostazioni e rilascio del modello. |

Sul bundle macOS la sequenza **Registra → Stop → Trascrivi** ha salvato WAV, checkpoint e TXT. Su una copia del profilo esistente, la ripresa offline ha riprodotto gli 840 segmenti e il TXT di riferimento. Le migliorie del core restano nel [TODO](todo.md). Il confronto delle risorse segue la verifica funzionale.
