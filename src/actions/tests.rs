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
    assert!(super::tickets::reserve(
        "11111111-1111-4111-8111-111111111111",
        request_id
    ));
    let mut event = serde_json::json!({
        "senderPluginId": "@synra-plugin/starter",
        "event": EVENT_RESPONSE,
        "from": "11111111-1111-4111-8111-111111111111",
        "requestId": "network-envelope-request",
        "payload": { "requestId": request_id, "status": "ok", "value": "done" }
    });

    assert!(matches!(
        on_event(&event.to_string()),
        super::Outcome::Ok(_)
    ));
    event["payload"]["value"] = Value::from("duplicate");
    assert!(matches!(
        on_event(&event.to_string()),
        super::Outcome::Err(_)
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
    assert_eq!(parsed["value"], "done");
    assert!(super::tickets::poll(request_id).is_none());
    Ok(())
}

#[test]
fn responses_must_match_a_live_request_and_sender() {
    use super::{Outcome, tickets};
    let peer = "11111111-1111-4111-8111-111111111111";
    let mut event = serde_json::json!({
        "event": EVENT_RESPONSE, "from":peer, "senderPluginId":"@synra-plugin/starter",
        "payload":{"requestId":"fresh", "status":"ok"}
    });
    let rejected = |e: &Value| matches!(on_event(&e.to_string()), Outcome::Err(_));
    assert!(rejected(&event));
    assert!(tickets::reserve(peer, "fresh"));
    assert!(!tickets::reserve(peer, "fresh"));
    event["from"] = Value::from("22222222-2222-4222-8222-222222222222");
    assert!(rejected(&event));
    event["from"] = Value::from(peer);
    event["senderPluginId"] = Value::from("@other/plugin");
    assert!(rejected(&event));
    assert_eq!(
        tickets::poll("fresh")
            .and_then(|v| v["status"].as_str().map(str::to_owned))
            .as_deref(),
        Some("pending")
    );
    tickets::cancel("fresh");
    event["senderPluginId"] = Value::from("@synra-plugin/starter");
    assert!(rejected(&event));
}

#[test]
fn background_requests_do_not_evict_an_open_page() {
    use super::tickets;
    tickets::clear();
    assert!(tickets::reserve("peer", "view/1/1"));
    for i in 0..80 {
        assert!(tickets::reserve("peer", &i.to_string()));
    }
    assert!(tickets::poll("0").is_none());
    assert!(tickets::poll("view/1/1").is_some());
    assert!(tickets::poll("79").is_some());
    tickets::clear();
}
