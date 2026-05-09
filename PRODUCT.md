# Product

## Register

product

## Users

Power-user tecnici (dev, ricercatori, giornalisti) che registrano audio di sistema e riunioni per trascrizione/archiviazione. Sono comodi con desktop app dense, si aspettano controllo sui dettagli (profili audio, target di cattura per-app vs system-mix, mic mode), tollerano gergo tecnico ma rifiutano UI rumorose o ambigue. Lavorano spesso in parallelo a un IDE, un browser e una call: qaptar deve restare leggibile a colpo d'occhio anche quando non è in primo piano.

## Product Purpose

App desktop Tauri/Rust per catturare l'audio in uscita dal sistema (system-mix o per-app su Windows) opzionalmente con microfono, salvando WAV ad alta qualità destinati a pipeline di trascrizione. Successo = l'utente avvia/ferma una registrazione senza pensare, sa sempre cosa sta registrando, e i file finiscono dove se li aspetta con la qualità giusta.

## Brand Personality

Tecnico, sobrio, affidabile. Voce neutra e precisa, niente microcopy ammiccante. Lo strumento si fa notare solo quando deve (errori, livelli, stato di registrazione); per il resto si fa dimenticare. Tre parole guida: **strumento**, **calma**, **certezza**.

## Anti-references

- **Audacity/OBS legacy**: toolbar gigantesche, icone sgranate, pannelli flottanti, look anni 2000 da audio-tool denso.
- **iOS-skeumorfismo / consumer playful**: bottoni bombati in stile mobile, illustrazioni fumettose, microcopy emotivo.
- **Enterprise grigio Material/Bootstrap**: UI senza identità, pesi tipografici piatti, palette grigio default.
- Esclusi anche per ricaduta: SaaS gradient/glassmorphism, hero-metric template, gradient text decorativo.

## Design Principles

1. **Stato sempre leggibile.** A colpo d'occhio l'utente deve sapere se sta registrando, da quanto, su quale target, con quale profilo. Niente stati ambigui o impliciti.
2. **Zero-friction sul golden path.** Start/stop è l'azione primaria, gerarchicamente dominante. Settings, profili, log vivono in secondo piano e non distraggono dall'azione principale.
3. **Recoverable by default.** Errori e warning sono visibili ma non bloccanti; ogni azione distruttiva (reset, stop con perdita dati) richiede conferma esplicita.
4. **Densità informativa controllata.** Mostrare i metadata utili (livelli, timer, target, profilo) usando gerarchia tipografica e spaziatura, mai accumulando icone decorative o card ripetitive.

## Accessibility & Inclusion

Baseline pragmatica per MVP, non WCAG formale: navigazione da tastiera funzionante su tutti i controlli primari (start/stop, profilo, target, modali), focus visibile, contrasto adeguato per testo e stati di registrazione, rispetto di `prefers-reduced-motion`. Screen reader non target prioritario in questa fase ma evitare pattern che lo rendano impossibile in futuro (icone senza label accessibile sui controlli critici).
