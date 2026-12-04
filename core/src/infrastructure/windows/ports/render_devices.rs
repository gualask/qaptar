use crate::features::recording::dto::RenderDeviceInfo;
use crate::features::recording::ports::render_devices::RenderDevicesPort;
use crate::shared::kernel::anyhow_map;
use crate::shared::kernel::error::AppResult;

pub struct WindowsRenderDevicesPort;

impl RenderDevicesPort for WindowsRenderDevicesPort {
    fn list_render_devices(&self) -> AppResult<Vec<RenderDeviceInfo>> {
        let devices = anyhow_map::run("list render devices", || {
            anyhow_map::str_result(
                crate::infrastructure::windows::render_devices::list_render_devices(),
            )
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
