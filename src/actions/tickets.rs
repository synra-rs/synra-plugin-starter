//! One serialized guest instance owns the bounded set of in-flight exchanges.
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::VecDeque;

#[cfg(not(test))]
use synra_plugin_sdk::host as env;
#[cfg(test)]
mod env;
#[cfg(test)]
mod tests;

const LIMIT: usize = 32;
const WAIT_MS: u64 = 5000;
struct Ticket {
    peer: String,
    id: String,
    wire: String,
    deadline: u64,
    result: Option<Value>,
}

thread_local! {
    static TICKETS: RefCell<VecDeque<Ticket>> = const { RefCell::new(VecDeque::new()) };
}

/// A local poll key can be reused later. Never reuse it as a wire correlation ID.
pub(crate) fn reserve(peer: &str, id: &str) -> Option<String> {
    reserve_for(peer, id, WAIT_MS)
}

/// Allow 30 seconds of receiver review plus transport and callback delivery.
pub(super) fn reserve_clipboard(peer: &str, id: &str) -> Option<String> {
    reserve_for(peer, id, 40_000)
}

fn reserve_for(peer: &str, id: &str, wait_ms: u64) -> Option<String> {
    TICKETS.with_borrow_mut(|tickets| {
        if tickets.iter().any(|t| t.id == id) {
            return None;
        }
        if tickets.len() == LIMIT {
            // A flood of background actions must not evict the visible exchange.
            let index = tickets.iter().position(|t| !t.id.starts_with("view/"))?;
            tickets.remove(index);
        }
        let wire = env::env_request_id();
        tickets.push_back(Ticket {
            wire: wire.clone(),
            deadline: env::env_monotonic_ms().saturating_add(wait_ms),
            peer: peer.into(),
            id: id.into(),
            result: None,
        });
        Some(wire)
    })
}

pub(crate) fn deadline(id: &str) -> Option<u64> {
    TICKETS.with_borrow(|tickets| tickets.iter().find(|t| t.id == id).map(|t| t.deadline))
}

pub(super) fn deliver(peer: &str, wire: &str, mut value: Value) -> bool {
    TICKETS.with_borrow_mut(|tickets| {
        let Some(ticket) = tickets
            .iter_mut()
            .find(|t| t.wire == wire && t.peer == peer)
        else {
            return false;
        };
        if ticket.result.is_some()
            || env::env_monotonic_ms() >= ticket.deadline
            || !matches!(value["status"].as_str(), Some("ok" | "error"))
        {
            return false;
        }
        value["requestId"] = Value::String(ticket.id.clone());
        ticket.result = Some(value);
        true
    })
}

/// Consume a completed reply once. Missing tickets cannot wait forever.
pub(crate) fn poll(id: &str) -> Option<Value> {
    TICKETS.with_borrow_mut(|tickets| {
        let index = tickets.iter().position(|t| t.id == id)?;
        let ticket = tickets.get(index)?;
        if ticket.result.is_none() && env::env_monotonic_ms() < ticket.deadline {
            return Some(json!({"status":"pending", "requestId":id}));
        }
        // A reply accepted in time wins even if the UI was suspended until later.
        Some(
            tickets
                .remove(index)?
                .result
                .unwrap_or_else(|| json!({"status":"error","code":"timeout","requestId":id})),
        )
    })
}

pub(crate) fn cancel(id: &str) {
    TICKETS.with_borrow_mut(|tickets| tickets.retain(|t| t.id != id));
}

pub(crate) fn clear() {
    TICKETS.with_borrow_mut(VecDeque::clear);
}
