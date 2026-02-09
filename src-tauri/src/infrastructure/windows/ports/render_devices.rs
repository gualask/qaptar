use crate::shared::error::AppResult;
use crate::features::recording::dto::RenderDeviceInfo;
use crate::features::recording::ports::render_devices::RenderDevicesPort;
use crate::infrastructure::error;

pub struct WindowsRenderDevicesPort;

impl RenderDevicesPort for WindowsRenderDevicesPort {
    fn list_render_devices(&self) -> AppResult<Vec<RenderDeviceInfo>> {
        let devices = error::run("list render devices", || {
            error::str_result(crate::infrastructure::windows::render_devices::list_render_devices())
        })?;
        Ok(devices
            .into_iter()
            .map(
                |(id, name, is_default, is_default_communications)| RenderDeviceInfo {
                    id,
                    name,
                    is_default,
                    is_default_communications,
                },
            )
            .collect())
    }
}
