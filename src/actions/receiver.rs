//! Validate remote requests and reply through the host SDK.

use super::{
    EVENT_APPS_LIST, EVENT_APPS_OPEN, EVENT_CLIPBOARD_READ_SELECTION, EVENT_CLIPBOARD_WRITE,
    EVENT_INSPECT, EVENT_OPEN_URL, EVENT_RESPONSE, MAX_REQUEST_ID, MAX_TEXT, approval,
    is_device_id, is_supported_url, refused, tickets, valid_app,
};
use serde_json::Value;
use synra_plugin_sdk::{Outcome, host};

pub(crate) fn on_event(event_json: &str) -> Outcome {
    let event = match serde_json::from_str::<Value>(event_json) {
        Ok(Value::Object(value)) => value,
        _ => return refused("badArgument", "event context is not valid JSON"),
    };
    let name = match event.get("event").and_then(Value::as_str) {
        Some(value) => value,
        None => return refused("badArgument", "event context has no event name"),
    };
    let payload = match event.get("payload") {
        Some(Value::Object(value)) => value,
        _ => return refused("badArgument", "event context has no object payload"),
    };
    if name == "_synra.device.changed"
        && !event.contains_key("senderPluginId")
        && payload.is_empty()
    {
        // Delivery invalidates the host snapshot. A visible page re-reads authorized devices.
        return Outcome::Ok(String::new());
    }
    let from = match event.get("from").and_then(Value::as_str) {
        Some(value) if is_device_id(value) => value,
        _ => return refused("badArgument", "event context has no valid sender device"),
    };
    if name == "_synra.plugin.status.checked" && !event.contains_key("senderPluginId") {
        let ticket = event.get("requestId").and_then(Value::as_str);
        return if ticket.is_some_and(|id| crate::view::setup::deliver(from, id, payload)) {
            Outcome::Ok(String::new())
        } else {
            refused("stale", "no matching plugin check")
        };
    }
    if name == "_synra.action.completed" && !event.contains_key("senderPluginId") {
        let ticket = event
            .get("requestId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let status = payload
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let action = payload
            .get("action")
            .and_then(Value::as_str)
            .unwrap_or_default();
        return match approval::finish(
            from,
            ticket,
            action,
            status,
            payload.get("text").and_then(Value::as_str),
        ) {
            Some((wire, outcome)) => reply(from, &wire, outcome),
            None => refused("stale", "no matching approval"),
        };
    }
    if event.get("senderPluginId").and_then(Value::as_str) != Some("@synra-plugin/starter") {
        return refused("badArgument", "unexpected sender plugin");
    }
    if name == EVENT_RESPONSE {
        let Some(request_id) = payload.get("requestId").and_then(Value::as_str) else {
            return refused("badArgument", "event response has no request id");
        };
        if request_id.is_empty() || request_id.len() > MAX_REQUEST_ID {
            return refused("badArgument", "event response request id is invalid");
        }
        return if tickets::deliver(from, request_id, Value::Object(payload.clone())) {
            Outcome::Ok(String::new())
        } else {
            refused("stale", "unknown, foreign or completed response")
        };
    }
    let request_id = match payload.get("requestId").and_then(Value::as_str) {
        Some(value) if !value.is_empty() && value.len() <= MAX_REQUEST_ID => value,
        _ => return refused("badArgument", "event payload has no valid request id"),
    };
    match name {
        EVENT_INSPECT => reply(
            from,
            request_id,
            Outcome::Ok(
                serde_json::json!({
                    "starter": env!("CARGO_PKG_VERSION"),
                    "sdk": host::env_sdk_version(),
                    "kind": host::env_host_kind(),
                })
                .to_string(),
            ),
        ),
        EVENT_OPEN_URL => match payload.get("url").and_then(Value::as_str) {
            Some(url) if is_supported_url(url) => review(from, request_id, approval::LINK, || {
                host::platform_open_url(url)
            }),
            _ => reply(
                from,
                request_id,
                refused("badArgument", "event URL is invalid"),
            ),
        },
        EVENT_CLIPBOARD_WRITE => match payload.get("text").and_then(Value::as_str) {
            Some(text) if text.len() <= MAX_TEXT => {
                review(from, request_id, approval::COPY, || {
                    host::platform_write_clipboard(text)
                })
            }
            _ => reply(
                from,
                request_id,
                refused("badArgument", "event clipboard text is invalid"),
            ),
        },
        EVENT_CLIPBOARD_READ_SELECTION if payload.len() == 1 => review(
            from,
            request_id,
            approval::SELECTION,
            host::platform_read_selection,
        ),
        EVENT_APPS_LIST => reply(
            from,
            request_id,
            guarded(approval::APP, || {
                Outcome::Ok(Value::Array(host_app_catalog()).to_string())
            }),
        ),
        EVENT_APPS_OPEN => {
            let Some(app_id) = payload.get("appId").and_then(Value::as_str) else {
                return reply(
                    from,
                    request_id,
                    refused("badArgument", "event app id is invalid"),
                );
            };
            if !valid_app(app_id) {
                return reply(
                    from,
                    request_id,
                    refused("badArgument", "event app id is invalid"),
                );
            }
            review(from, request_id, approval::APP, || {
                if !host_app_catalog().iter().any(|app| app["id"] == app_id) {
                    return refused("unregistered", "unregistered application");
                }
                host::platform_open_path(&format!("synra-app://{app_id}"))
            })
        }
        _ => reply(
            from,
            request_id,
            refused("notImplemented", "this plugin does not handle that event"),
        ),
    }
}

fn review(
    from: &str,
    request: &str,
    action: &'static str,
    run: impl FnOnce() -> Outcome,
) -> Outcome {
    match approval::reserve(from, request, action, guarded(action, run)) {
        Ok(()) => Outcome::Ok(String::new()),
        Err(error) => reply(from, request, error),
    }
}

fn guarded(capability: &str, run: impl FnOnce() -> Outcome) -> Outcome {
    if host::env_can(capability) {
        run()
    } else {
        refused(
            "unavailable",
            "receiver lacks permission or platform support",
        )
    }
}

fn reply(from: &str, request_id: &str, outcome: Outcome) -> Outcome {
    let payload = match outcome {
        Outcome::Ok(value) => {
            let value = serde_json::from_str::<Value>(&value).unwrap_or(Value::String(value));
            serde_json::json!({
                "requestId": request_id,
                "status": "ok",
                "value": value,
            })
        }
        Outcome::Err(error) => serde_json::json!({
            "requestId": request_id,
            "status": "error",
            "code": error.code,
        }),
    };
    match host::device_send(from, EVENT_RESPONSE, &payload.to_string()) {
        Outcome::Ok(_) => Outcome::Ok(String::new()),
        Outcome::Err(error) => Outcome::Err(error),
    }
}

fn host_app_catalog() -> Vec<Value> {
    host::platform_capabilities()
        .into_iter()
        .filter_map(|entry| {
            let value = entry.strip_prefix("synra-app:")?;
            let (id, name) = value.split_once('\t')?;
            if !valid_app(id) || name.trim().is_empty() || name.len() > 128 {
                return None;
            }
            Some(serde_json::json!({ "id": id, "name": name }))
        })
        .take(32)
        .collect()
}
