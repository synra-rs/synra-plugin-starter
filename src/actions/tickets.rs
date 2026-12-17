//! One serialized guest instance owns the bounded set of in-flight exchanges.
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::VecDeque;

const LIMIT: usize = 32;
struct Ticket {
    peer: String,
    id: String,
    result: Option<Value>,
}

thread_local! {
    static TICKETS: RefCell<VecDeque<Ticket>> = const { RefCell::new(VecDeque::new()) };
}

pub(crate) fn reserve(peer: &str, id: &str) -> bool {
    TICKETS.with_borrow_mut(|tickets| {
        if tickets.iter().any(|t| t.id == id) {
            return false;
        }
        if tickets.len() == LIMIT {
            // A flood of background actions must not evict the visible exchange.
            let Some(index) = tickets.iter().position(|t| !t.id.starts_with("view/")) else {
                return false;
            };
            tickets.remove(index);
        }
        tickets.push_back(Ticket {
            peer: peer.into(),
            id: id.into(),
            result: None,
        });
        true
    })
}

pub(super) fn deliver(peer: &str, id: &str, value: Value) -> bool {
    TICKETS.with_borrow_mut(|tickets| {
        let Some(ticket) = tickets.iter_mut().find(|t| t.id == id && t.peer == peer) else {
            return false;
        };
        if ticket.result.is_some() || !matches!(value["status"].as_str(), Some("ok" | "error")) {
            return false;
        }
        ticket.result = Some(value);
        true
    })
}

/// Consume a completed reply once. Missing tickets cannot wait forever.
pub(crate) fn poll(id: &str) -> Option<Value> {
    TICKETS.with_borrow_mut(|tickets| {
        let index = tickets.iter().position(|t| t.id == id)?;
        if tickets.get(index)?.result.is_none() {
            return Some(json!({"status":"pending", "requestId":id}));
        }
        tickets.remove(index)?.result
    })
}

pub(crate) fn cancel(id: &str) {
    TICKETS.with_borrow_mut(|tickets| tickets.retain(|t| t.id != id));
}

pub(crate) fn clear() {
    TICKETS.with_borrow_mut(VecDeque::clear);
}
