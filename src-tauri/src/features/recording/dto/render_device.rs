use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct RenderDeviceInfo {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub is_default_communications: bool,
}

