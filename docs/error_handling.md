# Error handling

Questo documento descrive come il core rappresenta gli errori e come la shell li mostra all’utente.

Obiettivi:
- mantenere il *golden path* (audio / DSP) pulito e senza overhead inutile;
- avere errori **tipizzati e stabili** in domain e application (contratto interno);
- consentire **diagnostica ricca** in infrastructure senza inquinare il layering;
- scrivere in italiano solo ciò che legge l’utente, in un posto solo.

## Regole

### 1) Contratto unico: `AppError` + `AppResult`

- In `domain/` e `application/` dei moduli (servizi e port) si usano **solo** `AppResult<T> = Result<T, AppError>` e `AppError`, definiti in [error.rs](../core/src/shared/kernel/error.rs).
- Vietato esporre `anyhow::Result` o `anyhow::Error` nelle signature di servizi e port.
- I messaggi di `AppError` sono in inglese: finiscono nei log, non davanti all’utente.

### 2) Errori propri di un modulo: `AppError::Rule`

Quando l’utente va informato di un caso specifico, il modulo definisce un errore tipizzato nel proprio `domain/errors.rs`: `RunError` in transcription, `CaptureError` in recording.

- Il servizio lo solleva con `AppError::from_rule(errore)`.
- La shell lo ritrova per tipo con `error.rule::<T>()`, senza confrontare stringhe.

### 3) Diagnostica in infrastructure (`anyhow`)

- In `infrastructure/` `anyhow` si usa **solo internamente** per contesto e propagazione.
- I metodi che implementano un port restituiscono `AppResult`: [`anyhow_map::run`](../core/src/shared/kernel/anyhow_map.rs) mappa un `std::io::Error` in `AppError::Io` e il resto in `AppError::Infrastructure`, con la catena di contesto nel messaggio.

### 4) Testi per l’utente solo nella shell

- [`ui/errors.rs`](../src-rune/src/ui/errors.rs) definisce `UserText` e i testi italiani delle varianti comuni di `AppError`.
- Ogni modulo della shell scrive i testi dei propri errori ed eventi in `messages.rs` (`rule_text`).
- [`app/mod.rs`](../src-rune/src/app/mod.rs) compone l’`impl UserText for AppError`: prima i testi dei moduli, poi quelli comuni.

### 5) Control plane vs data plane

- **Control plane** (discovery processi, setup dispositivi, apertura file, validazioni): può fallire e usare `AppResult`.
- **Data plane real-time** (loop/callback audio/DSP): non deve creare errori “normali”:
  - validare e preparare tutto prima di entrare nel loop;
  - nel loop usare segnali leggeri (flag/counters/stato) e demandare formattazione/logging fuori dal percorso hot.

## Esempi minimi

### Infrastructure: implementare un port

Da [processes.rs](../core/src/recording/infrastructure/windows/ports/processes.rs):

```rust
impl ProcessesPort for WindowsProcessesPort {
    fn list_processes(&self) -> AppResult<Vec<ProcessInfo>> {
        let processes = anyhow_map::run("list processes", || {
            anyhow_map::str_result(
                crate::recording::infrastructure::windows::processes::list_processes(),
            )
        })?;
        // …
    }
}
```

### Modulo: sollevare un errore tipizzato e dargli un testo

```rust
// core: recording/application/capture_target/per_app.rs
return Err(AppError::from_rule(CaptureError::AppNotRunning));

// shell: recording/messages.rs
pub fn rule_text(error: &AppError) -> Option<String> {
    Some(match error.rule::<CaptureError>()? {
        CaptureError::AppNotRunning => "L'app scelta non è in esecuzione.".into(),
        // …
    })
}
```

## Guardrail pratici

- `domain/` e `application/` dei moduli e `shared/` (fuori da `kernel/anyhow_map.rs`) non devono contenere `anyhow::`.
- I port non devono ritornare `Result<_, String>`.
- Le stringhe “ad hoc” non devono attraversare servizi e port: se esistono in codice di infrastructure, vanno mappate ad `AppError` prima del confine (`anyhow_map::str_result`).
