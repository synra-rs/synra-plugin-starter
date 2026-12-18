//! A new review can arrive before an older completion leaves the event queue.
//! Keep routing keys only. At one admission per two seconds, 24 slots cover
//! the full 40-second sender deadline, including out-of-order completions.
use super::refused;
use serde_json::Value;
use std::{cell::RefCell, collections::VecDeque};
use synra_plugin_sdk::Outcome;

pub(super) const SELECTION: &str = "platform:read-selection";
pub(super) const APP: &str = "platform:open-path";
pub(super) const LINK: &str = "platform:open-url";
pub(super) const COPY: &str = "platform:write-clipboard";

struct Pending {
    action: &'static str,
    peer: String,
    wire: String,
    ticket: String,
}

thread_local! {
    static REVIEWS: RefCell<VecDeque<Pending>> = const { RefCell::new(VecDeque::new()) };
}

pub(super) fn reserve(
    peer: &str,
    wire: &str,
    action: &'static str,
    result: Outcome,
) -> Result<(), Outcome> {
    let Outcome::Ok(json) = result else {
        return Err(result);
    };
    let ticket = serde_json::from_str::<Value>(&json)
        .ok()
        .and_then(|v| v["approval"].as_str().map(str::to_owned))
        .filter(|ticket| !ticket.is_empty() && ticket.len() <= 128)
        .ok_or_else(|| refused("unsupported", "receiver cannot confirm this action"))?;
    REVIEWS.with_borrow_mut(|entries| {
        if entries.len() == 24 {
            entries.pop_front();
        }
        entries.push_back(Pending {
            action,
            peer: peer.into(),
            wire: wire.into(),
            ticket,
        });
    });
    Ok(())
}

pub(super) fn finish(
    peer: &str,
    ticket: &str,
    action: &str,
    status: &str,
    text: Option<&str>,
) -> Option<(String, Outcome)> {
    let result = match (action, status) {
        (SELECTION, "completed") => {
            let selected = text.filter(|s| !s.trim().is_empty() && s.len() <= super::MAX_TEXT)?;
            Outcome::Ok(Value::from(selected).to_string())
        }
        (SELECTION, "failed") => refused("selectionFailed", "selection unavailable"),
        (APP, "completed") => Outcome::Ok(r#"{"status":"started"}"#.into()),
        (APP, "failed") => refused("launchFailed", "application launch failed"),
        (LINK, "completed") => Outcome::Ok(r#"{"status":"dispatched"}"#.into()),
        (COPY, "completed") => Outcome::Ok(r#"{"status":"written"}"#.into()),
        (_, "declined") => refused("declined", "request declined"),
        (_, "expired") => refused("expired", "approval expired"),
        (LINK, "failed") => refused("openFailed", "browser handoff failed"),
        (COPY, "failed") => refused("clipboardFailed", "clipboard write failed"),
        _ => return None,
    };
    REVIEWS.with_borrow_mut(|entries| {
        let index = entries
            .iter()
            .position(|p| p.action == action && p.peer == peer && p.ticket == ticket)?;
        Some((entries.remove(index)?.wire, result))
    })
}

pub(crate) fn clear() {
    REVIEWS.with_borrow_mut(VecDeque::clear);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn admit(key: &str, action: &'static str) {
        let admission = serde_json::json!({"approval":key});
        assert!(reserve("peer", key, action, Outcome::Ok(admission.to_string())).is_ok());
    }

    #[test]
    fn selection_is_disclosed_once_and_keeps_json_literals_as_text() {
        clear();
        admit("one", SELECTION);
        for invalid in [None, Some(""), Some("   ")] {
            assert!(finish("peer", "one", SELECTION, "completed", invalid).is_none());
        }
        let completion = |from| finish(from, "one", SELECTION, "completed", Some("null"));
        assert!(completion("other").is_none());
        assert!(matches!(completion("peer"), Some((_,Outcome::Ok(body))) if body == r#""null""#));
        assert!(completion("peer").is_none());
        admit("two", SELECTION);
        assert!(matches!(
            finish("peer", "two", SELECTION, "declined", Some("private")),
            Some((_, Outcome::Err(_)))
        ));
    }

    #[test]
    fn interleaved_reviews_bind_action_and_ticket() {
        clear();
        admit("app", APP);
        assert!(finish("peer", "app", LINK, "completed", None).is_none());
        assert!(
            matches!(finish("peer","app",APP,"completed",None),Some((_,Outcome::Ok(data))) if data.contains("started"))
        );
        admit("first", LINK);
        admit("next", COPY);
        assert!(finish("peer", "first", COPY, "completed", None).is_none());
        assert!(finish("peer", "next", LINK, "failed", None).is_none());
        assert!(
            matches!(finish("peer","next",COPY,"declined",None), Some((id, Outcome::Err(_))) if id == "next")
        );
        assert!(
            matches!(finish("peer","first",LINK,"completed",None), Some((id, Outcome::Ok(data))) if id == "first" && data.contains("dispatched"))
        );
    }

    #[test]
    fn approval_is_neither_success_nor_transferable() {
        clear();
        assert!(reserve("peer", "wire", COPY, Outcome::Ok(String::new())).is_err());
        admit("ticket", COPY);
        assert!(finish("other", "ticket", COPY, "completed", None).is_none());
        assert!(finish("peer", "old", COPY, "completed", None).is_none());
        assert!(finish("peer", "ticket", COPY, "unknown", None).is_none());
        assert!(
            matches!(finish("peer","ticket",COPY,"declined",None), Some((id,Outcome::Err(_))) if id == "ticket")
        );
        assert!(finish("peer", "ticket", COPY, "completed", None).is_none());
    }
}
