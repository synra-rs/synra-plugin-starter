//! Starter showcase actions and their bounded argument validation.

use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use synra_plugin_sdk::{Error, Outcome, host};

mod receiver;
#[cfg(test)]
mod tests;

pub(crate) use receiver::on_event;

pub const OPEN_URL: &str = "starter.open-url";
pub const CLIPBOARD_READ_SELECTION: &str = "starter.clipboard-read-selection";
pub const CLIPBOARD_WRITE: &str = "starter.clipboard-write";
pub const APPS_LIST: &str = "starter.apps-list";
pub const APPS_OPEN: &str = "starter.apps-open";
pub const RESPONSE_POLL: &str = "starter.response-poll";

pub const EVENT_OPEN_URL: &str = "_plugin.@synra-plugin/starter.open-url";
pub const EVENT_CLIPBOARD_READ_SELECTION: &str =
    "_plugin.@synra-plugin/starter.clipboard-read-selection";
pub const EVENT_CLIPBOARD_WRITE: &str = "_plugin.@synra-plugin/starter.clipboard-write";
pub const EVENT_APPS_LIST: &str = "_plugin.@synra-plugin/starter.apps-list";
pub const EVENT_APPS_OPEN: &str = "_plugin.@synra-plugin/starter.apps-open";
pub const EVENT_RESPONSE: &str = "_plugin.@synra-plugin/starter.response";

const MAX_ARGS: usize = 64 * 1024;
const MAX_TEXT: usize = 64 * 1024;
const MAX_URL: usize = 2048;
const MAX_APP_ID: usize = 128;
const MAX_REQUEST_ID: usize = 128;
const MAX_RESPONSES: usize = 64;

static RESPONSES: OnceLock<Mutex<HashMap<String, Value>>> = OnceLock::new();

fn responses() -> &'static Mutex<HashMap<String, Value>> {
    RESPONSES.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(crate) fn declare() -> Outcome {
    for (name, schema) in [
        (
            OPEN_URL,
            r#"{"type":"object","properties":{"target":{"type":"string"},"requestId":{"type":"string"},"url":{"type":"string"}},"required":["target","requestId","url"],"additionalProperties":false}"#,
        ),
        (
            CLIPBOARD_READ_SELECTION,
            r#"{"type":"object","properties":{"target":{"type":"string"},"requestId":{"type":"string"}},"required":["target","requestId"],"additionalProperties":false}"#,
        ),
        (
            CLIPBOARD_WRITE,
            r#"{"type":"object","properties":{"target":{"type":"string"},"requestId":{"type":"string"},"text":{"type":"string"}},"required":["target","requestId","text"],"additionalProperties":false}"#,
        ),
        (
            APPS_LIST,
            r#"{"type":"object","properties":{"target":{"type":"string"},"requestId":{"type":"string"}},"required":["target","requestId"],"additionalProperties":false}"#,
        ),
        (
            APPS_OPEN,
            r#"{"type":"object","properties":{"target":{"type":"string"},"requestId":{"type":"string"},"appId":{"type":"string"}},"required":["target","requestId","appId"],"additionalProperties":false}"#,
        ),
        (
            RESPONSE_POLL,
            r#"{"type":"object","properties":{"requestId":{"type":"string"}},"required":["requestId"],"additionalProperties":false}"#,
        ),
    ] {
        if let Outcome::Err(error) = host::action_declare(name, schema) {
            return Outcome::Err(error);
        }
    }
    Outcome::Ok(String::new())
}

pub(crate) fn invoke(name: &str, args: &str) -> Outcome {
    if args.len() > MAX_ARGS {
        return refused("badArgument", "showcase arguments exceed 64 KiB");
    }
    let value = match serde_json::from_str::<Value>(args) {
        Ok(Value::Object(value)) => value,
        Ok(_) => return refused("badArgument", "showcase arguments must be a JSON object"),
        Err(_) => return refused("badArgument", "showcase arguments are not valid JSON"),
    };

    match name {
        RESPONSE_POLL => poll_response(&value),
        OPEN_URL => {
            let target = match required_string(&value, "target", 64) {
                Ok(value) => value,
                Err(error) => return error,
            };
            let url = match required_string(&value, "url", MAX_URL) {
                Ok(value) => value,
                Err(error) => return error,
            };
            if !is_device_id(target) {
                return refused("badArgument", "target must be a canonical device id");
            }
            if !is_supported_url(url) {
                return refused("badArgument", "only http and https URLs are supported");
            }
            let request_id = match request_id(&value) {
                Ok(value) => value,
                Err(error) => return error,
            };
            send(
                target,
                EVENT_OPEN_URL,
                serde_json::json!({ "requestId": request_id, "url": url }),
            )
        }
        CLIPBOARD_READ_SELECTION => {
            let target = match target(&value) {
                Ok(value) => value,
                Err(error) => return error,
            };
            let request_id = match request_id(&value) {
                Ok(value) => value,
                Err(error) => return error,
            };
            send(
                target,
                EVENT_CLIPBOARD_READ_SELECTION,
                serde_json::json!({ "requestId": request_id }),
            )
        }
        CLIPBOARD_WRITE => {
            let target = match target(&value) {
                Ok(value) => value,
                Err(error) => return error,
            };
            let text = match required_string(&value, "text", MAX_TEXT) {
                Ok(value) => value,
                Err(error) => return error,
            };
            let request_id = match request_id(&value) {
                Ok(value) => value,
                Err(error) => return error,
            };
            send(
                target,
                EVENT_CLIPBOARD_WRITE,
                serde_json::json!({ "requestId": request_id, "text": text }),
            )
        }
        APPS_LIST => {
            let target = match target(&value) {
                Ok(value) => value,
                Err(error) => return error,
            };
            let request_id = match request_id(&value) {
                Ok(value) => value,
                Err(error) => return error,
            };
            send(
                target,
                EVENT_APPS_LIST,
                serde_json::json!({ "requestId": request_id }),
            )
        }
        APPS_OPEN => {
            let target = match target(&value) {
                Ok(value) => value,
                Err(error) => return error,
            };
            let app_id = match required_string(&value, "appId", MAX_APP_ID) {
                Ok(value) => value,
                Err(error) => return error,
            };
            if app_id.trim().is_empty() {
                return refused("badArgument", "appId cannot be empty");
            }
            let request_id = match request_id(&value) {
                Ok(value) => value,
                Err(error) => return error,
            };
            send(
                target,
                EVENT_APPS_OPEN,
                serde_json::json!({ "requestId": request_id, "appId": app_id }),
            )
        }
        _ => refused("actionNotFound", "unknown Starter showcase action"),
    }
}

fn target(value: &serde_json::Map<String, Value>) -> Result<&str, Outcome> {
    let target = required_string(value, "target", 64)?;
    if !is_device_id(target) {
        return Err(refused(
            "badArgument",
            "target must be a canonical device id",
        ));
    }
    Ok(target)
}

fn request_id(value: &serde_json::Map<String, Value>) -> Result<&str, Outcome> {
    required_string(value, "requestId", MAX_REQUEST_ID)
}

fn required_string<'a>(
    value: &'a serde_json::Map<String, Value>,
    key: &str,
    max: usize,
) -> Result<&'a str, Outcome> {
    let Some(value) = value.get(key).and_then(Value::as_str) else {
        return Err(refused(
            "badArgument",
            "required showcase argument is missing",
        ));
    };
    if value.is_empty() || value.len() > max {
        return Err(refused(
            "badArgument",
            "showcase argument has an invalid length",
        ));
    }
    Ok(value)
}

fn send(target: &str, event: &str, payload: Value) -> Outcome {
    let request_id = payload
        .get("requestId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    match host::device_send(target, event, &payload.to_string()) {
        Outcome::Ok(_) => Outcome::Ok(
            serde_json::json!({ "status": "queued", "requestId": request_id }).to_string(),
        ),
        Outcome::Err(error) => Outcome::Err(error),
    }
}

fn poll_response(value: &serde_json::Map<String, Value>) -> Outcome {
    let request_id = match request_id(value) {
        Ok(value) => value,
        Err(error) => return error,
    };
    let Ok(mut responses) = responses().lock() else {
        return refused("internal", "event response storage is unavailable");
    };
    Outcome::Ok(
        responses
            .remove(request_id)
            .unwrap_or_else(|| serde_json::json!({ "status": "pending", "requestId": request_id }))
            .to_string(),
    )
}

fn is_supported_url(value: &str) -> bool {
    (value.starts_with("https://") || value.starts_with("http://"))
        && !value.chars().any(char::is_whitespace)
        && value.len() <= MAX_URL
}

fn is_device_id(value: &str) -> bool {
    value.len() == 36
        && value.as_bytes().iter().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                *byte == b'-'
            } else {
                matches!(*byte, b'0'..=b'9' | b'a'..=b'f')
            }
        })
}

fn refused(code: &str, message: &str) -> Outcome {
    Outcome::Err(Error {
        code: code.to_owned(),
        message: message.to_owned(),
        details: None,
    })
}
