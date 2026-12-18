//! The host serializes all callbacks on the same instance as the event handlers.
use crate::actions::{self, tickets};
use std::cell::RefCell;
use synra_plugin_sdk::views::{
    Interaction, ViewContext, ViewEffect, ViewError, ViewInput, ViewTree,
};
use synra_plugin_sdk::{host, peer_check::PeerCheck};

mod devices;
mod exchange;
mod files;
mod render;
#[cfg(test)]
mod tests;

const PERMISSIONS: &[(&str, &str)] = &[
    ("打开链接", "platform:open-url"),
    ("写入剪贴板", "platform:write-clipboard"),
    ("分享选区", "platform:read-selection"),
    ("启动应用", "platform:open-path"),
];

thread_local! {
    static PAGE: RefCell<Option<Page>> = const { RefCell::new(None) };
}

pub(crate) fn deliver_check(event: &serde_json::Value) -> bool {
    PAGE.with_borrow_mut(|slot| {
        slot.as_mut()
            .and_then(|page| page.check.as_mut())
            .is_some_and(|check| check.receive(event, host::env_monotonic_ms()))
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Menu {
    Main,
    Links,
    Clipboard,
}

struct Page {
    menu: Menu,
    context: ViewContext,
    revision: u64,
    devices: devices::Picker,
    exchange: exchange::Exchange,
    files: Option<files::Panel>,
    check: Option<PeerCheck>,
}

impl Page {
    fn new(context: ViewContext) -> Self {
        Self {
            menu: Menu::Main,
            context,
            revision: 0,
            devices: devices::Picker::default(),
            exchange: exchange::Exchange::default(),
            files: None,
            check: None,
        }
    }

    fn interact(&mut self, event: Interaction) -> Result<ViewEffect, ViewError> {
        if event.id != self.context.id || event.request <= self.revision {
            return Err(ViewError::Stale);
        }
        self.revision = event.request;
        if let Some(files) = &mut self.files {
            if files.interact(event)? {
                self.files = None;
            }
            return Ok(ViewEffect::Refresh);
        }
        if self.check.is_some() && !matches!(event.input, ViewInput::Press) {
            return Err(ViewError::Rejected);
        }
        match event.input {
            ViewInput::Press => {}
            ViewInput::Attachment(_) => return Err(ViewError::Rejected),
            ViewInput::Submitted(text) => {
                let peer = self.devices.targets.online().ok_or(ViewError::Rejected)?;
                let (name, args) = match (self.menu, event.node, event.binding.as_str()) {
                    (Menu::Links, 26, "openCustom") if text.len() <= 2048 => {
                        (actions::OPEN_URL, serde_json::json!({"url":text.trim()}))
                    }
                    (Menu::Clipboard, 27, "writeCustom") if text.len() <= actions::MAX_TEXT => {
                        (actions::CLIPBOARD_WRITE, serde_json::json!({"text":text}))
                    }
                    _ => return Err(ViewError::Rejected),
                };
                let ticket = format!("view/{}/{}", self.context.id, event.request);
                self.exchange.queue(peer, ticket, name, args)?;
                return Ok(self.exchange.effect());
            }
        }
        match (event.node, event.binding.as_str()) {
            (80, "files") if self.devices.targets.online().is_none() => {
                self.files = Some(files::Panel::default());
            }
            (10..=15, "select") if self.devices.targets.online().is_none() => {
                if self.devices.select(event.node)? {
                    self.exchange.clear();
                }
            }
            (16, "previous") if self.devices.targets.online().is_none() => {
                self.devices.targets.turn(false)?
            }
            (17, "next") if self.devices.targets.online().is_none() => {
                self.devices.targets.turn(true)?
            }
            (18, "change") if self.devices.targets.online().is_some() => {
                self.check = None;
                self.devices.targets.deselect();
                self.exchange.clear();
                self.menu = Menu::Main;
            }
            (22, "cancel") if self.exchange.waiting() => self.exchange.cancel(),
            _ => {
                let target = self.devices.targets.online().ok_or(ViewError::Rejected)?;
                if self.exchange.waiting() {
                    return Err(ViewError::Rejected);
                }
                if let Some(check) = self.check.as_mut() {
                    if event.node == 25 && event.binding == "back" {
                        self.check = None;
                        return Ok(ViewEffect::Refresh);
                    }
                    return check.interact(&target.id, event.node, &event.binding);
                }
                match (self.menu, event.node, event.binding.as_str()) {
                    (Menu::Main, 120, "checkSetup") => {
                        self.exchange.clear();
                        let (check, effect) = PeerCheck::begin(&target.id, "Starter", PERMISSIONS);
                        self.check = Some(check);
                        return Ok(effect);
                    }
                    (Menu::Main, 23, "links") => self.menu = Menu::Links,
                    (Menu::Main, 24, "clipboard") => self.menu = Menu::Clipboard,
                    (Menu::Links | Menu::Clipboard, 25, "back") => self.menu = Menu::Main,
                    (Menu::Main, 30..=31 | 40..=71, _)
                    | (Menu::Links, 32..=33, _)
                    | (Menu::Clipboard, 34..=35, _) => {
                        let ticket = format!("view/{}/{}", self.context.id, event.request);
                        self.exchange
                            .start(target, ticket, event.node, &event.binding)?;
                        return Ok(self.exchange.effect());
                    }
                    _ => return Err(ViewError::Rejected),
                }
                self.exchange.clear();
            }
        }
        Ok(ViewEffect::Refresh)
    }

    fn read(&mut self) -> ViewTree {
        if let Some(files) = &mut self.files {
            return files.read();
        }
        if self.devices.update(devices::paired()) {
            self.check = None;
            self.exchange.clear();
            self.menu = Menu::Main;
        }
        if let Some(check) = self.check.as_mut() {
            check.refresh(host::env_monotonic_ms());
        }
        self.exchange.receive();
        self.tree()
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        self.exchange.clear();
    }
}

pub(crate) fn reset() {
    PAGE.set(None);
    files::clear();
}

#[cfg(target_arch = "wasm32")]
impl synra_plugin_sdk::views::Guest for crate::guest::Plugin {
    fn open(context: ViewContext) -> Result<ViewTree, ViewError> {
        if context.entry != "starter" || PAGE.with_borrow(Option::is_some) {
            return Err(ViewError::Unavailable);
        }
        let mut page = Page::new(context);
        let tree = page.read();
        PAGE.set(Some(page));
        Ok(tree)
    }

    fn read(id: u64) -> Result<ViewTree, ViewError> {
        PAGE.with_borrow_mut(|slot| {
            slot.as_mut()
                .filter(|p| p.context.id == id)
                .map(Page::read)
                .ok_or(ViewError::Stale)
        })
    }

    fn interact(event: Interaction) -> Result<ViewEffect, ViewError> {
        PAGE.with_borrow_mut(|slot| slot.as_mut().ok_or(ViewError::Stale)?.interact(event))
    }

    fn close(id: u64) {
        if PAGE.with_borrow(|slot| slot.as_ref().is_some_and(|p| p.context.id == id)) {
            PAGE.set(None);
        }
    }
}

/// Keep untrusted labels within the host's UTF-8 and directionality rules.
fn label(input: &str, limit: usize) -> String {
    let value: String = input.chars()
        .filter(|c| !c.is_control() && !matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
        .take(limit)
        .collect();
    value.trim().to_owned()
}
