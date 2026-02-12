//! Synchronization primitives used by the mic+render recording path.
//!
//! This module keeps mic queue timeline alignment, jitter handling and
//! slow drift correction policies.

mod controller;
mod stats;
mod timeline;

pub(super) use controller::SyncController;
pub(super) use stats::{AlignSyncStats, AutoTuneStats, PacketSyncStats, SyncWindowStats};
pub(super) use timeline::MicQueueTimeline;

#[cfg(test)]
mod tests;
