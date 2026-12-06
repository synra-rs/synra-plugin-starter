use super::{EVENT_RESPONSE, RESPONSE_POLL, invoke, is_device_id, is_supported_url, on_event};
use serde_json::Value;
use std::error::Error;

#[test]
fn validates_only_canonical_device_ids() {
    assert!(is_device_id("11111111-1111-4111-8111-111111111111"));
    assert!(!is_device_id("Laptop"));
    assert!(!is_device_id("ABCDEFAB-1111-4111-8111-111111111111"));
    assert!(!is_device_id("11111111111141118111111111111111"));
}

#[test]
fn validates_http_urls_without_accepting_commands() {
    assert!(is_supported_url("https://synra-app.dev"));
    assert!(is_supported_url("http://localhost:8080"));
    assert!(!is_supported_url("file:///tmp/private"));
    assert!(!is_supported_url("https://example.com/a b"));
}

#[test]
fn stores_remote_responses_under_the_payload_request_id() -> Result<(), Box<dyn Error>> {
    let request_id = "01TESTREQUEST0000000000000000";
    let event = serde_json::json!({
        "event": EVENT_RESPONSE,
        "from": "11111111-1111-4111-8111-111111111111",
        "requestId": "network-envelope-request",
        "payload": { "requestId": request_id, "status": "ok", "value": "done" }
    });

    assert!(matches!(
        on_event(&event.to_string()),
        super::Outcome::Ok(_)
    ));
    let result = invoke(
        RESPONSE_POLL,
        &serde_json::json!({ "requestId": request_id }).to_string(),
    );
    let super::Outcome::Ok(value) = result else {
        return Err(std::io::Error::other("the stored response should be readable").into());
    };
    let parsed: Value = serde_json::from_str(&value)?;
    assert_eq!(parsed["requestId"], request_id);
    assert_eq!(parsed["status"], "ok");
    Ok(())
}
