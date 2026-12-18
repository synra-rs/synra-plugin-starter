//! A new review can arrive before an older completion leaves the event queue.
//! Keep routing keys only. At one admission per two seconds, 24 slots cover
//! the full 40-second sender deadline, including out-of-order completions.
use super::refused;
use serde_json::Value;
use std::{cell::RefCell, collections::VecDeque};
use synra_plugin_sdk::Outcome;

struct Pending {
    peer: String,
    wire: String,
    ticket: String,
}

thread_local! {
    static REVIEWS: RefCell<VecDeque<Pending>> = const { RefCell::new(VecDeque::new()) };
}

pub(super) fn reserve(peer: &str, wire: &str, result: Outcome) -> Result<(), Outcome> {
    let Outcome::Ok(json) = result else {
        return Err(result);
    };
    let ticket = serde_json::from_str::<Value>(&json)
        .ok()
        .and_then(|v| v["approval"].as_str().map(str::to_owned))
        .filter(|ticket| !ticket.is_empty() && ticket.len() <= 128)
        .ok_or_else(|| refused("unsupported", "receiver cannot confirm the write"))?;
    REVIEWS.with_borrow_mut(|entries| {
        if entries.len() == 24 {
            entries.pop_front();
        }
        entries.push_back(Pending {
            peer: peer.into(),
            wire: wire.into(),
            ticket,
        });
    });
    Ok(())
}

pub(super) fn finish(peer: &str, ticket: &str, status: &str) -> Option<(String, Outcome)> {
    let result = match status {
        "written" => Outcome::Ok(r#"{"status":"written"}"#.into()),
        "declined" => refused("declined", "clipboard request declined"),
        "expired" => refused("expired", "clipboard approval expired"),
        "failed" => refused("clipboardFailed", "clipboard write failed"),
        _ => return None,
    };
    REVIEWS.with_borrow_mut(|entries| {
        let index = entries
            .iter()
            .position(|p| p.peer == peer && p.ticket == ticket)?;
        Some((entries.remove(index)?.wire, result))
    })
}

pub(crate) fn clear() {
    REVIEWS.with_borrow_mut(VecDeque::clear);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn later_review_does_not_steal_an_earlier_result() {
        clear();
        for key in ["first", "next"] {
            let admission = serde_json::json!({"approval":key});
            assert!(reserve("peer", key, Outcome::Ok(admission.to_string())).is_ok());
        }
        assert!(matches!(finish("peer", "first", "written"), Some((id, _)) if id == "first"));
        assert!(matches!(finish("peer", "next", "declined"), Some((id, _)) if id == "next"));
    }

    #[test]
    fn approval_is_neither_success_nor_transferable() {
        clear();
        assert!(reserve("peer", "wire", Outcome::Ok(String::new())).is_err());
        assert!(
            reserve(
                "peer",
                "wire",
                Outcome::Ok(r#"{"approval":"ticket"}"#.into())
            )
            .is_ok()
        );
        assert!(finish("other", "ticket", "written").is_none());
        assert!(finish("peer", "old", "written").is_none());
        assert!(finish("peer", "ticket", "unknown").is_none());
        assert!(
            matches!(finish("peer","ticket","declined"), Some((id,Outcome::Err(_))) if id == "wire")
        );
        assert!(finish("peer", "ticket", "written").is_none());
    }
}
