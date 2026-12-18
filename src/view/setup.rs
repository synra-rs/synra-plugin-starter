//! A host-private status reply can offer a sync review. It never authorizes
//! sending a package, activating a plugin or running the operation being checked.
use super::{PAGE, ViewEffect, ViewError};
use serde_json::{Map, Value};
use synra_plugin_sdk::{Outcome, host, views::ViewNode as Node};

#[cfg(test)]
mod tests;

const PERMISSIONS: [(&str, &str); 4] = [
    ("打开链接", "platform:open-url"),
    ("写入剪贴板", "platform:write-clipboard"),
    ("分享选区", "platform:read-selection"),
    ("启动应用", "platform:open-path"),
];

#[derive(PartialEq, Eq)]
enum State {
    Waiting,
    Missing,
    Notice(&'static str),
}

pub(super) struct Check {
    peer: String,
    ticket: String,
    deadline: u64,
    expires: u64,
    operation: Option<&'static str>,
    state: State,
}

impl Check {
    pub(super) fn begin(peer: &str) -> (Self, ViewEffect) {
        Self::request(peer, None)
    }

    fn request(peer: &str, permission: Option<(&'static str, &'static str)>) -> (Self, ViewEffect) {
        let now = host::env_monotonic_ms();
        let mut check = Self {
            peer: peer.into(),
            ticket: String::new(),
            deadline: now.saturating_add(6_000),
            // Use one scheduled refresh to retire stale suggestions even
            // when the panel is left open. The host checks its own lease.
            expires: now.saturating_add(59_000),
            operation: permission.map(|(title, _)| title),
            state: State::Waiting,
        };
        match host::device_plugin_status(peer, permission.map(|(_, cap)| cap)) {
            Outcome::Ok(id) if !id.is_empty() => {
                check.ticket = id;
                let effect = ViewEffect::RefreshSchedule(vec![check.deadline, check.expires]);
                (check, effect)
            }
            other => {
                check.state = State::Notice(match other {
                    Outcome::Err(e) if e.code == "device_offline" => "设备离线，请重新扫描",
                    Outcome::Err(e) if e.code == "capability_denied" => {
                        "请核对本机设备列表和发送权限"
                    }
                    _ => "无法发起检查，请稍后重试",
                });
                (check, ViewEffect::Refresh)
            }
        }
    }

    fn expire(&mut self, now: u64) {
        if self.state == State::Waiting && now >= self.deadline {
            self.state = State::Notice("检查超时，无法确定对端状态");
        } else if self.state == State::Missing && now >= self.expires {
            self.state = State::Notice("检查结果已过期，请重新检查");
        }
    }

    pub(super) fn refresh(&mut self) {
        self.expire(host::env_monotonic_ms());
    }

    fn receive(
        &mut self,
        peer: &str,
        ticket: &str,
        payload: &Map<String, Value>,
        now: u64,
    ) -> bool {
        self.expire(now);
        if self.state != State::Waiting
            || self.peer != peer
            || self.ticket != ticket
            || payload.len() != 1
        {
            return false;
        }
        self.state = match payload.get("status").and_then(Value::as_str) {
            Some("missing") => State::Missing,
            Some("awaitingConsent") => State::Notice("对端已安装，等待对方授权运行"),
            Some("disabled") => State::Notice("对端已停用，请对方在插件管理中启用"),
            Some("permissionRequired") => {
                State::Notice("对端未授予此权限，请对方检查插件权限和系统支持")
            }
            Some("enabled") if self.operation.is_some() => {
                State::Notice("对端已授予此权限。实际操作仍需系统支持和对方确认。")
            }
            Some("enabled") => State::Notice("对端已启用。可继续检查具体操作的权限。"),
            None if payload.get("error").is_some_and(Value::is_string) => {
                State::Notice("检查失败，无法确定对端状态")
            }
            _ => return false,
        };
        true
    }

    pub(super) fn render(&self, nodes: &mut Vec<Node>) {
        let message = match self.state {
            State::Waiting => "正在检查…",
            State::Missing => "对端未安装 Starter。可以请求发送插件包，由对方决定是否安装和授权。",
            State::Notice(text) => text,
        };
        nodes.push(Node::text(
            121,
            format!("{} · {message}", self.operation.unwrap_or("插件状态")),
        ));
        nodes.push(Node::button(25, "返回操作列表", "back", true));
        if self.state == State::Waiting {
            return;
        }
        if self.state == State::Missing {
            nodes.push(Node::button(122, "同步 Starter…", "syncStarter", true));
        }
        nodes.push(Node::button(120, "重新检查安装状态", "checkSetup", true));
        if self.state != State::Missing {
            nodes.push(Node::text(123, "仅查询下列权限，不会执行操作。"));
            for (i, (name, _)) in PERMISSIONS.iter().enumerate() {
                nodes.push(Node::button(
                    124 + i as u32,
                    format!("检查{name}权限"),
                    "checkAccess",
                    true,
                ));
            }
        }
    }

    pub(super) fn interact(
        &mut self,
        peer: &str,
        node: u32,
        binding: &str,
    ) -> Result<ViewEffect, ViewError> {
        if self.peer != peer || self.state == State::Waiting {
            return Err(ViewError::Stale);
        }
        let permission = match (node, binding) {
            (120, "checkSetup") => None,
            (124..=127, "checkAccess") if self.state != State::Missing => {
                Some(PERMISSIONS[(node - 124) as usize])
            }
            (122, "syncStarter") if self.state == State::Missing => {
                return Ok(self.sync(host::env_monotonic_ms()));
            }
            _ => return Err(ViewError::Rejected),
        };
        let (next, effect) = Self::request(peer, permission);
        *self = next;
        Ok(effect)
    }

    fn sync(&mut self, now: u64) -> ViewEffect {
        self.expire(now);
        if self.state != State::Missing {
            return ViewEffect::Refresh;
        }
        self.state = State::Notice("请重新检查对端安装状态。同步插件包后仍需对方安装并授权。");
        ViewEffect::request_sync(std::mem::take(&mut self.ticket))
    }
}

pub(crate) fn deliver(peer: &str, ticket: &str, payload: &Map<String, Value>) -> bool {
    PAGE.with_borrow_mut(|slot| {
        slot.as_mut()
            .and_then(|page| page.check.as_mut())
            .is_some_and(|check| check.receive(peer, ticket, payload, host::env_monotonic_ms()))
    })
}
