# Roadmap di Qaptar

Qaptar usa Rune come unica app del workspace Rust. L’identificatore del bundle resta `com.andrea.qaptar` per ritrovare configurazione, registrazioni e checkpoint. [Comandi di avvio e build](README.md#avvio)

## Conversione

| Area | Passaggio |
| --- | --- |
| App desktop | Interfaccia, tray, dialog di file e cartelle in `src-rune/`, divisa per capability come il core ([Architettura](docs/architecture.md)). |
| Registrazione | Mix di sistema o singola app, microfono opzionale con modalità Auto, profili WAV, livelli, timer e log diagnostico. Su Windows si può anche scegliere il dispositivo di uscita. |
| Trascrizione | Cohere Transcribe 2.0 e nano con transcribe.cpp, rilevatore del parlato Silero, checkpoint, ripresa che ritenta i blocchi non riusciti, nuova trascrizione di un WAV già trascritto e salvataggio del TXT. |
| Manutenzione | Pulizia dei lavori, ripristino delle impostazioni, download, ricerca e rilascio dei modelli. |

Sul bundle macOS la sequenza **Registra → Stop → Trascrivi** ha salvato WAV, checkpoint e TXT. Su una copia del profilo esistente, la ripresa offline ha riprodotto gli 840 segmenti e il TXT di riferimento. Le migliorie del core restano nel [TODO](todo.md). Il confronto delle risorse segue la verifica funzionale.

## Prossimi passi

- Verificare su Windows la stessa sequenza, più cattura per app con attesa dell’audio, dispositivo di uscita, microfono Auto e log diagnostico.
- Provare su Windows lo zip della build `alpha` di GitHub Actions ([Windows](README.md#windows)).
- Provare Teams su macOS con il microfono fisico in modalità Auto durante una chiamata. Le [prove con Chrome e WebKit](todo.md) hanno verificato l’isolamento tra app.
