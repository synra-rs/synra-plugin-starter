use super::{Menu, Page, ViewTree, exchange::DEMOS, label};
use synra_plugin_sdk::{host, views::ViewNode as Node};

pub(super) fn short(id: &str) -> &str {
    id.get(id.len().saturating_sub(8)..).unwrap_or("?")
}

impl Page {
    pub(super) fn tree(&self) -> ViewTree {
        let mut nodes = Vec::new();
        if let Some(target) = self.devices.targets.online() {
            nodes.push(Node::status(
                20,
                format!(
                    "目标电脑 · {} · {}",
                    label(&target.name, 18),
                    short(&target.id)
                ),
            ));
            nodes.push(Node::button(18, "更换电脑", "change", true));
            if !self.exchange.message.is_empty() {
                nodes.push(Node::text(21, &self.exchange.message));
            }
            if self.exchange.waiting() {
                nodes.push(Node::button(22, "停止等待", "cancel", true));
            } else {
                self.operations(&mut nodes);
            }
        } else {
            self.picker(&mut nodes);
        }
        let children: Vec<_> = nodes.iter().map(|n| n.id).collect();
        nodes.push(Node::column(1, children));
        ViewTree { root: 1, nodes }
    }

    fn operations(&self, nodes: &mut Vec<Node>) {
        if let Some(check) = &self.check {
            check.render(nodes);
            return;
        }
        for (i, (_, name)) in self.exchange.apps.iter().enumerate() {
            nodes.push(Node::button(
                40 + i as u32,
                format!("打开 · {name}"),
                "launch",
                true,
            ));
        }
        let (heading, items) = match self.menu {
            Menu::Main => ("设备诊断与远程操作", &DEMOS[..2]),
            Menu::Links => ("选择要在目标电脑打开的链接", &DEMOS[2..4]),
            Menu::Clipboard => ("仅在目标电脑允许时传递文本", &DEMOS[4..]),
        };
        nodes.push(Node::text(19, heading));
        match self.menu {
            Menu::Links => nodes.push(Node::edit_text(
                26,
                "自定义 HTTPS 链接（需对端确认）",
                "openCustom",
                2048,
            )),
            Menu::Clipboard => nodes.push(Node::edit_text(
                27,
                "发送单行文本，需对端确认（最多 1 KiB）",
                "writeCustom",
                1024,
            )),
            Menu::Main => {}
        }
        for &(id, binding, title) in items {
            nodes.push(Node::button(id, title, binding, true));
        }
        if self.menu == Menu::Main {
            nodes.push(Node::button(23, "打开链接…", "links", true));
            nodes.push(Node::button(24, "传递文本…", "clipboard", true));
            nodes.push(Node::button(120, "检查对端安装与权限…", "checkSetup", true));
        } else {
            nodes.push(Node::button(25, "返回操作列表", "back", true));
        }
    }

    fn picker(&self, nodes: &mut Vec<Node>) {
        let theme = if self.context.dark {
            "深色"
        } else {
            "浅色"
        };
        nodes.push(Node::status(
            2,
            format!(
                "Starter {} · SDK {}",
                env!("CARGO_PKG_VERSION"),
                label(&host::env_sdk_version(), 18)
            ),
        ));
        nodes.push(Node::text(
            3,
            format!(
                "{} · {} · {} · WIT {}",
                label(&host::env_host_kind(), 18),
                label(&self.context.language, 24),
                theme,
                synra_plugin_sdk::CONTRACT_VERSION
            ),
        ));
        nodes.push(super::files::entry());
        nodes.push(Node::text(
            4,
            self.devices
                .message
                .unwrap_or("选择一台电脑，可先检查对端的安装和授权状态"),
        ));
        for (i, d) in self.devices.targets.visible().iter().enumerate() {
            let state = if d.online { "在线" } else { "离线" };
            nodes.push(Node::button(
                10 + i as u32,
                format!("{state} · {} · {}", label(&d.name, 18), short(&d.id)),
                "select",
                d.online,
            ));
        }
        for (id, next, title, binding) in [
            (16, false, "上一页", "previous"),
            (17, true, "下一页", "next"),
        ] {
            if self.devices.targets.can_turn(next) {
                nodes.push(Node::button(id, title, binding, true));
            }
        }
    }
}
