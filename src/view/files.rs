//! The picker and both confirmations belong to the host. The guest receives
//! a single-use handle and may keep only its own transfer ID after the click.
mod progress;

use super::{devices, label, render::short};
use progress::Phase;
use std::cell::RefCell;
use synra_plugin_sdk::{
    Outcome, host,
    views::{Interaction, ViewError, ViewInput, ViewNode as Node, ViewTree},
};

const PAGE: usize = 6;

struct Job {
    id: String,
    peer: String,
}

thread_local! {
    // Keep a running transfer reachable across view closes, not across
    // deactivation. Neither a file path nor the approval handle is retained.
    static LAST: RefCell<Option<Job>> = const { RefCell::new(None) };
}

pub(super) fn entry() -> Node {
    let title = LAST.with_borrow(|last| {
        if last.is_some() {
            "查看文件发送记录"
        } else {
            "发送文件…"
        }
    });
    Node::button(80, title, "files", true)
}

pub(super) fn clear() {
    LAST.set(None);
}

#[derive(Default)]
pub(super) struct Panel {
    start: usize,
    recipients: Vec<String>,
    more: bool,
    phase: Option<Phase>,
    notice: Option<&'static str>,
}

impl Panel {
    pub fn read(&mut self) -> ViewTree {
        let mut nodes = vec![
            Node::status(81, "发送文件"),
            Node::button(82, "返回 Starter", "fileBack", true),
        ];
        self.recipients.clear();
        self.more = false;
        self.phase = None;
        if let Some(message) = self.notice {
            nodes.push(Node::text(83, message));
        }
        LAST.with_borrow(|last| match last {
            Some(job) => self.progress(job, &mut nodes),
            None => self.picker(&mut nodes),
        });
        let children: Vec<_> = nodes.iter().map(|n| n.id).collect();
        nodes.push(Node::column(1, children));
        ViewTree { root: 1, nodes }
    }

    fn picker(&mut self, nodes: &mut Vec<Node>) {
        if ![
            "device:list",
            "device:send:*",
            "file:transfer:send",
            "file:transfer:read",
        ]
        .iter()
        .all(|cap| host::env_can(cap))
        {
            nodes.push(Node::text(
                84,
                "请在插件管理中允许查看设备、发送消息、发送文件和读取进度。",
            ));
            return;
        }
        let mut peers = match devices::paired() {
            Ok(peers) => peers,
            Err(message) => {
                nodes.push(Node::text(84, message));
                return;
            }
        };
        peers.retain(|p| p.online);
        if peers.is_empty() {
            nodes.push(Node::text(84, "没有在线的已配对设备，请先配对或重新扫描。"));
            return;
        }
        nodes.push(Node::text(
            84,
            "选择在线设备，对方无需安装 Starter。连接未加密，请勿发送敏感文件。",
        ));
        if self.start >= peers.len() {
            self.start = 0;
        }
        self.more = peers.len() > self.start + PAGE;
        for (i, peer) in peers.into_iter().skip(self.start).take(PAGE).enumerate() {
            let node = 100 + 2 * i as u32;
            nodes.push(Node::text(
                node,
                format!("{} · {}", label(&peer.name, 18), short(&peer.id)),
            ));
            nodes.push(Node::select_file(node + 1, peer.id.clone(), "pickFile"));
            self.recipients.push(peer.id);
        }
        if self.start > 0 {
            nodes.push(Node::button(85, "上一页", "filePrev", true));
        }
        if self.more {
            nodes.push(Node::button(86, "下一页", "fileNext", true));
        }
    }

    fn progress(&mut self, job: &Job, nodes: &mut Vec<Node>) {
        let (phase, message) = match host::transfer_status(&job.id) {
            Outcome::Ok(raw) => progress::read(&raw),
            Outcome::Err(_) => progress::unknown(),
        };
        self.phase = Some(phase);
        nodes.push(Node::text(87, format!("接收设备 · {}", short(&job.peer))));
        nodes.push(Node::status(88, message));
        match phase {
            Phase::Active => nodes.push(Node::button(89, "取消发送", "stopFile", true)),
            Phase::Cancelling => {}
            Phase::Finished => nodes.push(Node::button(90, "发送其他文件", "newFile", true)),
            Phase::Unknown => {
                nodes.push(Node::button(90, "停止跟踪并返回设备列表", "newFile", true))
            }
        }
    }

    pub fn interact(&mut self, event: Interaction) -> Result<bool, ViewError> {
        self.notice = None;
        match (event.node, event.binding.as_str(), event.input) {
            (82, "fileBack", ViewInput::Press) => return Ok(true),
            (85, "filePrev", ViewInput::Press) if !self.recipients.is_empty() && self.start > 0 => {
                self.start -= PAGE;
            }
            (86, "fileNext", ViewInput::Press) if self.more => self.start += PAGE,
            (101..=111, "pickFile", ViewInput::Attachment(handle)) if event.node % 2 == 1 => {
                let index = ((event.node - 101) / 2) as usize;
                let peer = self.recipients.get(index).ok_or(ViewError::Stale)?;
                if LAST.with_borrow(Option::is_some) {
                    return Err(ViewError::Stale);
                }
                match host::transfer_send(&handle) {
                    Outcome::Ok(id) => LAST.set(Some(Job {
                        id,
                        peer: peer.clone(),
                    })),
                    Outcome::Err(_) => {
                        self.notice = Some("未能提交，请检查设备连接、权限和文件状态。")
                    }
                }
            }
            (89, "stopFile", ViewInput::Press) if self.phase == Some(Phase::Active) => {
                LAST.with_borrow(|last| {
                    let job = last.as_ref().ok_or(ViewError::Stale)?;
                    if !matches!(host::transfer_cancel(&job.id), Outcome::Ok(_)) {
                        self.notice = Some("未能确认取消，请查看最新状态。");
                    }
                    Ok(())
                })?;
            }
            (90, "newFile", ViewInput::Press)
                if matches!(self.phase, Some(Phase::Finished | Phase::Unknown)) =>
            {
                clear();
                self.start = 0;
            }
            _ => return Err(ViewError::Rejected),
        }
        Ok(false)
    }
}
