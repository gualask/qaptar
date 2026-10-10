# Error handling (Rust backend)

Obiettivi:
- mantenere il *golden path* (audio / DSP) pulito e senza overhead inutile;
- avere errori **tipizzati e stabili** in domain/features (contratto interno);
- consentire **diagnostica ricca** in infrastructure senza inquinare il layering.

## Regole (non negoziabili)

### 1) Contratto unico in features: `AppError` + `AppResult`
- In `src-tauri/src/features/**` (service, usecases, ports) si usano **solo**:
  - `AppResult<T> = Result<T, AppError>`
  - `AppError` (enum tipizzato)
- Vietato esporre `anyhow::Result` o `anyhow::Error` nelle signature pubbliche di features/ports.

### 2) Diagnostica in infrastructure (`anyhow`)
- In `src-tauri/src/infrastructure/**` usare `anyhow` **solo internamente** per contesto/propagazione (`Context`), e poi mappare a `AppError` nelle implementazioni dei ports.
- I metodi che implementano una `Port` **devono** restituire `AppResult` e mappare gli errori verso `AppError`.

### 3) Mapping verso UI solo al confine interface
- In `src-tauri/src/interface/**`:
  - i commands Tauri continuano a ritornare `Result<T, String>` (o un tipo serializzabile);
  - la conversione `AppError -> String` (o -> DTO errore) avviene **solo qui**.

### 4) Control plane vs data plane
- **Control plane** (discovery processi, setup dispositivi, apertura file, validazioni): può fallire e usare `AppResult`.
- **Data plane real-time** (loop/callback audio/DSP): non deve creare errori “normali”:
  - validare e preparare tutto prima di entrare nel loop;
  - nel loop usare segnali leggeri (flag/counters/stato) e demandare formattazione/logging fuori dal percorso hot.

## Esempi minimi

### Infrastructure: aggiungere contesto e poi mappare (esempio con `anyhow`)
```rust
use anyhow::{Context, Result as AnyResult};
use crate::shared::error::{AppError, AppResult};

fn open_device_impl(id: &str) -> AnyResult<()> {
  do_open(id).with_context(|| format!("open device {id}"))?;
  Ok(())
}

pub fn open_device_port(id: &str) -> AppResult<()> {
  open_device_impl(id).map_err(|e| AppError::infrastructure("open_device", e.to_string()))
}
```

### Interface: convertire a `String`
```rust
service.do_thing().map_err(|e| e.to_string())
```

## Guardrail pratici (convenzioni PR)
- `src-tauri/src/features/**` e `src-tauri/src/domain/**` non devono contenere `anyhow::`.
- Le `ports` non devono ritornare `Result<_, String>`.
- Le stringhe “ad hoc” non devono attraversare features/ports: se esistono in codice legacy di infrastructure, vanno mappate a `AppError` prima della boundary.
