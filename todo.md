# TODO

## Dimensioni massime wav 4 giga
- gestire lo split in più file in caso si raggiunga il limite

## Diarization
- riconoscere gli interlocutori

## Resampling backend (pluggable)
- Verificare se il backend attuale (software) è sufficiente per la qualità di trascrizione e, se necessario, aggiungere un backend alternativo (mantenendo l’astrazione pluggable).




Raccomandazioni (pratiche e incremental)

  - Spostare la DSP “pure” fuori da infrastructure (o rinominare la documentazione): oggi domain/dsp è vuoto (src-tauri/src/domain/dsp/mod.rs:1) mentre la
    DSP è cross-platform e starebbe bene in domain o shared.
  - Aggiungere pochi test di invarianti DSP (anche senza suite ampia): channel mapping, resampler flush, dither range, limiter non produce NaN/Inf.
  - Allineare docs/architecture.md allo stato attuale (o viceversa): oggi ci sono placeholder (coreaudio vuoto, ports vuoto) che rendono il documento “più
    avanti” del codice.