use crate::shared::error::AppResult;
use crate::features::recording::dto::RenderDeviceInfo;

pub trait RenderDevicesPort: Send + Sync {
    fn list_render_devices(&self) -> AppResult<Vec<RenderDeviceInfo>>;
}
