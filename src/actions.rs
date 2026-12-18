//! Starter showcase actions and their bounded argument validation.

use serde_json::Value;

use synra_plugin_sdk::{Error, Outcome, host};

pub(crate) mod approval;
mod receiver;
#[cfg(test)]
mod tests;
pub(crate) mod tickets;

pub(crate) use receiver::on_event;

pub const INSPECT: &str = "starter.inspect";
pub const EVENT_INSPECT: &str = "_plugin.@synra-plugin/starter.inspect";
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
pub(crate) const MAX_TEXT: usize = 1024;
const MAX_URL: usize = 2048;
const MAX_APP_ID: usize = 128;
const MAX_REQUEST_ID: usize = 128;

pub(crate) fn invoke(name: &str, args: &str) -> Outcome {
    if args.len() > MAX_ARGS {
        return refused("badArgument", "showcase arguments exceed 64 KiB");
    }
    let value = match serde_json::from_str::<Value>(args) {
        Ok(value @ Value::Object(_)) => value,
        Ok(_) => return refused("badArgument", "showcase arguments must be a JSON object"),
        Err(_) => return refused("badArgument", "showcase arguments are not valid JSON"),
    };

    if name == RESPONSE_POLL {
        return poll_response(&value);
    }
    let id = match request_id(&value) {
        Ok(id) if !id.starts_with("view/") => id,
        _ => return refused("badArgument", "invalid or reserved request id"),
    };
    let target = match target(&value) {
        Ok(target) => target,
        Err(error) => return error,
    };
    send(name, target, id, &value)
}

/// Both action and page callers use the same validation and correlation rules.
pub(crate) fn send(name: &str, target: &str, id: &str, args: &Value) -> Outcome {
    if !is_device_id(target) {
        return refused("badArgument", "invalid target");
    }
    let mut payload = serde_json::json!({});
    let event = match name {
        INSPECT => EVENT_INSPECT,
        CLIPBOARD_READ_SELECTION => EVENT_CLIPBOARD_READ_SELECTION,
        APPS_LIST => EVENT_APPS_LIST,
        OPEN_URL => {
            let Some(url) = args["url"].as_str().filter(|url| is_supported_url(url)) else {
                return refused("badArgument", "invalid web address");
            };
            payload["url"] = Value::from(url);
            EVENT_OPEN_URL
        }
        CLIPBOARD_WRITE => {
            let Some(text) = args["text"]
                .as_str()
                .filter(|v| !v.is_empty() && v.len() <= MAX_TEXT)
            else {
                return refused("badArgument", "invalid clipboard text");
            };
            payload["text"] = Value::from(text);
            EVENT_CLIPBOARD_WRITE
        }
        APPS_OPEN => {
            let Some(app) = args["appId"].as_str().filter(|v| valid_app(v)) else {
                return refused("badArgument", "invalid app identifier");
            };
            payload["appId"] = Value::from(app);
            EVENT_APPS_OPEN
        }
        _ => return refused("actionNotFound", "unknown Starter showcase action"),
    };
    if !host::env_can("event:subscribe:_plugin.@synra-plugin/starter.*") {
        return refused("capabilityDenied", "response subscription is unavailable");
    }
    let ticket = if matches!(
        name,
        CLIPBOARD_WRITE | CLIPBOARD_READ_SELECTION | OPEN_URL | APPS_OPEN
    ) {
        tickets::reserve_review(target, id)
    } else {
        tickets::reserve(target, id)
    };
    let Some(wire) = ticket else {
        return refused("busy", "duplicate request or full queue");
    };
    payload["requestId"] = Value::String(wire);
    match host::device_send(target, event, &payload.to_string()) {
        Outcome::Ok(_) => {
            Outcome::Ok(serde_json::json!({ "status": "queued", "requestId": id }).to_string())
        }
        Outcome::Err(error) => {
            tickets::cancel(id);
            Outcome::Err(error)
        }
    }
}

pub(crate) fn valid_app(id: &str) -> bool {
    id.len() <= MAX_APP_ID
        && id.strip_prefix("synra-app-").is_some_and(|tail| {
            !tail.is_empty()
                && tail
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        })
}

fn target(value: &Value) -> Result<&str, Outcome> {
    let target = required_string(value, "target", 64)?;
    if !is_device_id(target) {
        return Err(refused(
            "badArgument",
            "target must be a canonical device id",
        ));
    }
    Ok(target)
}

fn request_id(value: &Value) -> Result<&str, Outcome> {
    required_string(value, "requestId", MAX_REQUEST_ID)
}

fn required_string<'a>(value: &'a Value, key: &str, max: usize) -> Result<&'a str, Outcome> {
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

fn poll_response(value: &Value) -> Outcome {
    let request_id = match request_id(value) {
        Ok(value) => value,
        Err(error) => return error,
    };
    if request_id.starts_with("view/") {
        return refused("badArgument", "reserved request id");
    }
    let Some(value) = tickets::poll(request_id) else {
        return refused("notFound", "request expired or unknown");
    };
    Outcome::Ok(value.to_string())
}

fn is_supported_url(value: &str) -> bool {
    let Some(rest) = value.strip_prefix("https://") else {
        return false;
    };
    !rest.is_empty()
        && !rest.starts_with(['/', '?', '#'])
        && !rest
            .split(['/', '?', '#'])
            .next()
            .is_some_and(|host| host.contains(['@', '%']))
        && !rest.contains('\\')
        && !value
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '\\')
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
