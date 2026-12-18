//! Selection is always by device id. A reordered list cannot retarget a request.
use super::ViewError;
pub(super) use synra_plugin_sdk::DeviceTarget as Computer;
use synra_plugin_sdk::{devices::DesktopPicker, host};

pub(super) fn computers() -> Result<Vec<Computer>, &'static str> {
    if !host::env_can("device:list") {
        return Err("未授权读取设备，请在插件管理中允许 device:list");
    }
    host::device_list().map_err(|_| "读取设备失败，请刷新")
}

#[derive(Default)]
pub(super) struct Picker {
    pub targets: DesktopPicker,
    pub message: Option<&'static str>,
}

impl Picker {
    /// Losing the selected computer also retires its pending result.
    pub fn update(&mut self, peers: Result<Vec<Computer>, &'static str>) -> bool {
        self.message = peers.as_ref().err().copied();
        let lost = self.targets.update(peers.unwrap_or_default());
        if self.message.is_none() && self.targets.is_empty() {
            self.message = Some("没有已配对的电脑，请先在设备页配对");
        }
        if lost {
            self.message
                .get_or_insert("所选电脑已离线或移除，请重新选择");
        }
        lost
    }

    pub fn select(&mut self, node: u32) -> Result<bool, ViewError> {
        let i = node.checked_sub(10).ok_or(ViewError::Rejected)? as usize;
        self.targets.select(i)
    }
}
