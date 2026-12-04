use crate::features::recording::dto::RenderDeviceInfo;
use crate::shared::kernel::error::AppResult;

pub trait RenderDevicesPort: Send + Sync {
    fn list_render_devices(&self) -> AppResult<Vec<RenderDeviceInfo>>;
}
