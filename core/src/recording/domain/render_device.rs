use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct RenderDeviceInfo {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub is_default_communications: bool,
}

/// The id that stands for the system's default communications output, whichever
/// it is when a recording starts.
pub const COMMUNICATIONS_DEVICE: &str = "communications";
