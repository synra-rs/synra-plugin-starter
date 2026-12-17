//! Selection is always by device id. A reordered list cannot retarget a request.
use super::{ViewError, label};
use synra_plugin_sdk::{DeviceKind, host};

pub(super) const PAGE_SIZE: usize = 6;

pub(super) struct Computer {
    pub id: String,
    pub name: String,
    pub online: bool,
}

pub(super) fn computers() -> Result<Vec<Computer>, &'static str> {
    if !host::env_can("device:list") {
        return Err("未授权读取设备，请在插件管理中允许 device:list");
    }
    let devices = host::device_list().map_err(|_| "读取设备失败，请刷新")?;
    Ok(devices
        .into_iter()
        .filter(|d| matches!(d.kind, DeviceKind::Desktop))
        .map(|d| Computer {
            id: d.id,
            name: label(&d.name, 18),
            online: d.online,
        })
        .collect())
}

#[derive(Default)]
pub(super) struct Picker {
    peers: Vec<Computer>,
    start: usize,
    selected: Option<String>,
    pub message: Option<&'static str>,
}

impl Picker {
    /// Losing the selected computer also retires its pending result.
    pub fn update(&mut self, peers: Result<Vec<Computer>, &'static str>) -> bool {
        self.message = peers.as_ref().err().copied();
        self.peers = peers.unwrap_or_default();
        if self.start >= self.peers.len() {
            self.start = 0;
        }
        if self.message.is_none() && self.peers.is_empty() {
            self.message = Some("没有已配对的电脑，请先在设备页配对");
        }
        if self.selected.is_some() && self.online().is_none() {
            self.selected = None;
            self.message
                .get_or_insert("所选电脑已离线或移除，请重新选择");
            return true;
        }
        false
    }

    pub fn online(&self) -> Option<&Computer> {
        let selected = self.selected.as_ref()?;
        self.peers.iter().find(|p| &p.id == selected && p.online)
    }

    pub fn deselect(&mut self) {
        self.selected = None;
    }

    pub fn select(&mut self, node: u32) -> Result<bool, ViewError> {
        let i = node.checked_sub(10).ok_or(ViewError::Rejected)? as usize;
        let peer = self
            .visible()
            .get(i)
            .filter(|p| p.online)
            .ok_or(ViewError::Rejected)?;
        if self.selected.as_ref() == Some(&peer.id) {
            return Ok(false);
        }
        self.selected = Some(peer.id.clone());
        Ok(true)
    }

    pub fn visible(&self) -> &[Computer] {
        self.peers
            .get(self.start..self.peers.len().min(self.start + PAGE_SIZE))
            .unwrap_or_default()
    }

    pub fn can_turn(&self, next: bool) -> bool {
        if next {
            self.start + PAGE_SIZE < self.peers.len()
        } else {
            self.start >= PAGE_SIZE
        }
    }

    pub fn turn(&mut self, next: bool) -> Result<(), ViewError> {
        if !self.can_turn(next) {
            return Err(ViewError::Rejected);
        }
        if next {
            self.start += PAGE_SIZE;
        } else {
            self.start -= PAGE_SIZE;
        }
        Ok(())
    }
}
