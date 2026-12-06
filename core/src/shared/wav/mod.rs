mod error;
mod header;
mod reader;
mod writer;

pub use error::{Result, WavError};
pub use reader::WavReader;
pub use writer::WavWriter;

#[cfg(test)]
mod tests;
