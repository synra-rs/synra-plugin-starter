//! Validate remote requests and reply through the host SDK.

use super::{
    EVENT_APPS_LIST, EVENT_APPS_OPEN, EVENT_CLIPBOARD_READ_SELECTION, EVENT_CLIPBOARD_WRITE,
    EVENT_OPEN_URL, EVENT_RESPONSE, MAX_APP_ID, MAX_REQUEST_ID, MAX_RESPONSES, MAX_TEXT,
    is_device_id, is_supported_url, refused, responses,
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
    let from = match event.get("from").and_then(Value::as_str) {
        Some(value) if is_device_id(value) => value,
        _ => return refused("badArgument", "event context has no valid sender device"),
    };
    if name == EVENT_RESPONSE {
        let Some(request_id) = payload.get("requestId").and_then(Value::as_str) else {
            return refused("badArgument", "event response has no request id");
        };
        if request_id.is_empty() || request_id.len() > MAX_REQUEST_ID {
            return refused("badArgument", "event response request id is invalid");
        }
        let Ok(mut responses) = responses().lock() else {
            return refused("internal", "event response storage is unavailable");
        };
        if responses.len() >= MAX_RESPONSES {
            responses.clear();
        }
        responses.insert(request_id.to_owned(), Value::Object(payload.clone()));
        return Outcome::Ok(String::new());
    }
    let request_id = match payload.get("requestId").and_then(Value::as_str) {
        Some(value) if !value.is_empty() && value.len() <= MAX_REQUEST_ID => value,
        _ => return refused("badArgument", "event payload has no valid request id"),
    };
    match name {
        EVENT_OPEN_URL => match payload.get("url").and_then(Value::as_str) {
            Some(url) if is_supported_url(url) => {
                reply(from, request_id, host::platform_open_url(url))
            }
            _ => reply(
                from,
                request_id,
                refused("badArgument", "event URL is invalid"),
            ),
        },
        EVENT_CLIPBOARD_WRITE => match payload.get("text").and_then(Value::as_str) {
            Some(text) if text.len() <= MAX_TEXT => {
                reply(from, request_id, host::platform_write_clipboard(text))
            }
            _ => reply(
                from,
                request_id,
                refused("badArgument", "event clipboard text is invalid"),
            ),
        },
        EVENT_CLIPBOARD_READ_SELECTION => reply(
            from,
            request_id,
            host::platform_open_path("synra-selection://copy"),
        ),
        EVENT_APPS_LIST => reply(
            from,
            request_id,
            Outcome::Ok(host_app_catalog().to_string()),
        ),
        EVENT_APPS_OPEN => {
            let Some(app_id) = payload.get("appId").and_then(Value::as_str) else {
                return reply(
                    from,
                    request_id,
                    refused("badArgument", "event app id is invalid"),
                );
            };
            if app_id.is_empty() || app_id.len() > MAX_APP_ID || !app_id.starts_with("synra-app-") {
                return reply(
                    from,
                    request_id,
                    refused("badArgument", "event app id is invalid"),
                );
            }
            reply(
                from,
                request_id,
                host::platform_open_path(&format!("synra-app://{app_id}")),
            )
        }
        _ => reply(
            from,
            request_id,
            refused("notImplemented", "this plugin does not handle that event"),
        ),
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
            "message": error.message,
        }),
    };
    match host::device_send(from, EVENT_RESPONSE, &payload.to_string()) {
        Outcome::Ok(_) => Outcome::Ok(String::new()),
        Outcome::Err(error) => Outcome::Err(error),
    }
}

fn host_app_catalog() -> Value {
    Value::Array(
        host::platform_capabilities()
            .into_iter()
            .filter_map(|entry| {
                let value = entry.strip_prefix("synra-app:")?;
                let (id, name) = value.split_once('\t')?;
                if id.is_empty() || name.is_empty() {
                    return None;
                }
                Some(serde_json::json!({ "id": id, "name": name }))
            })
            .collect(),
    )
}
