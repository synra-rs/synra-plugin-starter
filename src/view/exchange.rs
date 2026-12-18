//! Separate local admission from the peer's correlated result.
#[cfg(test)]
mod tests;
use super::{ViewError, actions, devices::Computer, label, tickets};
use serde_json::{Value, json};
use synra_plugin_sdk::{Outcome, views::ViewEffect};

pub(super) const DEMOS: [(u32, &str, &str); 6] = [
    (30, "inspect", "检查对端 Starter 和 SDK 版本"),
    (31, "apps", "查询允许打开的应用"),
    (32, "docs", "在电脑打开 synra-app.dev"),
    (33, "source", "在电脑打开 Starter 的 GitHub 仓库"),
    (34, "write", "将 Hello from Synra 写入电脑剪贴板"),
    (35, "selection", "请求电脑上选中的文本"),
];

#[derive(Default)]
pub(super) struct Exchange {
    pending: Option<(String, &'static str)>,
    pub message: String,
    pub apps: Vec<(String, String)>,
}

impl Exchange {
    pub fn waiting(&self) -> bool {
        self.pending.is_some()
    }

    pub fn clear(&mut self) {
        if let Some((id, _)) = self.pending.take() {
            tickets::cancel(&id);
        }
        self.message.clear();
        self.apps.clear();
    }

    pub fn cancel(&mut self) {
        self.clear();
        self.message = "已停止等待。对端可能仍会处理已发送的请求。".into();
    }

    fn command(&self, node: u32, binding: &str) -> Result<(&'static str, Value), ViewError> {
        if let (40..=71, "launch") = (node, binding) {
            let (id, _) = self
                .apps
                .get((node - 40) as usize)
                .ok_or(ViewError::Rejected)?;
            return Ok((actions::APPS_OPEN, json!({"appId":id})));
        }
        if !DEMOS.iter().any(|(n, b, _)| *n == node && *b == binding) {
            return Err(ViewError::Rejected);
        }
        Ok(match binding {
            "inspect" => (actions::INSPECT, Value::Null),
            "apps" => (actions::APPS_LIST, Value::Null),
            "docs" => (actions::OPEN_URL, json!({"url":"https://synra-app.dev"})),
            "source" => (
                actions::OPEN_URL,
                json!({"url":"https://github.com/synra-rs/synra-plugin-starter"}),
            ),
            "write" => (actions::CLIPBOARD_WRITE, json!({"text":"Hello from Synra"})),
            "selection" => (actions::CLIPBOARD_READ_SELECTION, Value::Null),
            _ => return Err(ViewError::Rejected),
        })
    }

    pub fn start(
        &mut self,
        peer: &Computer,
        id: String,
        node: u32,
        binding: &str,
    ) -> Result<(), ViewError> {
        let (name, args) = self.command(node, binding)?;
        self.queue(peer, id, name, args)
    }

    pub fn queue(
        &mut self,
        peer: &Computer,
        id: String,
        name: &'static str,
        args: Value,
    ) -> Result<(), ViewError> {
        if self.waiting() {
            return Err(ViewError::Rejected);
        }
        self.clear();
        match actions::send(name, &peer.id, &id, &args) {
            Outcome::Ok(_) => {
                self.pending = Some((id, name));
                self.message = if name == actions::APPS_OPEN {
                    "正在等待对端回执，请在接收端首页核对应用并确认"
                } else if name == actions::OPEN_URL {
                    "正在等待对端回执，请在接收端首页核对网址并确认"
                } else if name == actions::CLIPBOARD_READ_SELECTION {
                    "等待对端回执，请在接收端首页预览并确认选区。连接未加密，请勿共享敏感内容"
                } else if name == actions::CLIPBOARD_WRITE {
                    "正在等待对端回执，请在接收端首页查看并确认剪贴板请求"
                } else {
                    "已加入发送队列，正在等待对端回执"
                }
                .into();
            }
            Outcome::Err(err) => self.message = failure(&err.code).to_owned(),
        }
        Ok(())
    }

    pub fn effect(&self) -> ViewEffect {
        self.pending
            .as_ref()
            .and_then(|(id, _)| tickets::deadline(id))
            .map_or(ViewEffect::Refresh, ViewEffect::RefreshAt)
    }

    pub fn receive(&mut self) {
        let Some((id, name)) = self.pending.as_ref() else {
            return;
        };
        let result = tickets::poll(id).unwrap_or_default();
        if result["status"] == "pending" {
            return;
        }
        let action = *name;
        self.pending = None;
        self.message = self.describe(action, &result);
    }

    fn describe(&mut self, action: &str, response: &Value) -> String {
        if response["status"] != "ok" {
            return failure(response["code"].as_str().unwrap_or_default()).into();
        }
        let value = &response["value"];
        match action {
            actions::INSPECT => {
                let (Some(plugin), Some(sdk)) = (value["starter"].as_str(), value["sdk"].as_str())
                else {
                    return "对端没有返回版本信息".into();
                };
                format!(
                    "对端已响应 · Starter {} · SDK {}",
                    label(plugin, 24),
                    label(sdk, 24)
                )
            }
            actions::APPS_LIST => {
                let Some(items) = value.as_array() else {
                    return "应用列表格式错误".into();
                };
                self.apps = items
                    .iter()
                    .take(32)
                    .filter_map(|app| {
                        let id = app["id"].as_str()?;
                        let name = label(app["name"].as_str()?, 24);
                        (actions::valid_app(id) && !name.is_empty()).then(|| (id.into(), name))
                    })
                    .collect();
                format!("对端允许打开 {} 个应用", self.apps.len())
            }
            actions::APPS_OPEN if value["status"] == "started" => "对端已启动应用".into(),
            actions::APPS_OPEN => "对端没有返回启动结果".into(),
            actions::OPEN_URL if value["status"] == "dispatched" => {
                "对端已将链接交给系统处理".into()
            }
            actions::OPEN_URL => "对端没有返回链接处理结果".into(),
            actions::CLIPBOARD_WRITE if value["status"] == "written" => {
                "对端已确认写入剪贴板".into()
            }
            actions::CLIPBOARD_WRITE => "对端没有返回写入结果".into(),
            actions::CLIPBOARD_READ_SELECTION => {
                let text = value.as_str().map(|v| label(v, 500)).unwrap_or_default();
                if text.is_empty() {
                    "对端没有选中文本".into()
                } else {
                    format!("选中文本 · {text}")
                }
            }
            _ => "对端已确认执行成功".into(),
        }
    }
}

fn failure(code: &str) -> &'static str {
    match code {
        "capabilityDenied" | "capability_denied" => "缺少权限，请检查两端的发送和事件订阅授权",
        "selectionFailed" => "无法读取选区，请在支持的窗口中选择一段短文本",
        "unsupported" | "notImplemented" => "对端暂不支持此操作",
        "unavailable" => "对端未开放此系统能力或尚未授权",
        "deviceOffline" | "device_offline" => "电脑已离线，请刷新设备列表",
        "timeout" => "等待超时，未收到执行结果。对端可能已执行，请核实后再操作。",
        "declined" => "对端已拒绝本次请求",
        "expired" => "对端确认已超时，本次请求未执行",
        "busy" => "对端正在处理其他请求，请稍后再试",
        "unregistered" => "应用已不在对端允许列表中，请重新查询",
        "launchFailed" => "应用无法启动，请在对端核对文件是否发生变化",
        "openFailed" => "对端未能将链接交给系统处理",
        "clipboardFailed" => "对端写入剪贴板失败",
        "badArgument" => "内容无效，请检查输入。链接仅支持 HTTPS。",
        _ => "请求失败，请检查连接和授权后重试",
    }
}
