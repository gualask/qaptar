mod error;
mod header;
mod reader;
mod repair;
mod writer;

pub use error::{Result, WavError};
pub use reader::WavReader;
pub use repair::repair_in_place;
pub use writer::WavWriter;

#[cfg(test)]
mod tests;
