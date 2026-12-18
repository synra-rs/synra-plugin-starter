use super::*;

fn waiting() -> Check {
    Check {
        peer: "peer".into(),
        ticket: "request".into(),
        deadline: 6000,
        expires: 59000,
        operation: None,
        state: State::Waiting,
    }
}

fn missing() -> Map<String, Value> {
    Map::from_iter([("status".into(), Value::from("missing"))])
}

#[test]
fn only_one_matching_explicit_absence_can_request_a_review() {
    let mut check = waiting();
    let mut payload = missing();
    assert!(!check.receive("other", "request", &payload, 1));
    assert!(!check.receive("peer", "previous", &payload, 1));
    payload.insert("error".into(), Value::from("offline"));
    assert!(!check.receive("peer", "request", &payload, 1));
    assert!(check.receive("peer", "request", &missing(), 2));
    assert!(!check.receive("peer", "request", &missing(), 3));
    assert!(matches!(check.sync(4), ViewEffect::RequestSync(id) if id == b"request"));
    assert!(matches!(check.sync(5), ViewEffect::Refresh));
}

#[test]
fn timeout_errors_and_expired_results_never_request_sync() {
    let mut pending = waiting();
    assert!(!pending.receive("peer", "request", &missing(), 6000));
    assert!(matches!(pending.sync(6001), ViewEffect::Refresh));
    let mut old = waiting();
    assert!(old.receive("peer", "request", &missing(), 100));
    assert!(matches!(old.sync(59000), ViewEffect::Refresh));
    let mut failed = waiting();
    let error = Map::from_iter([("error".into(), Value::from("offline"))]);
    assert!(failed.receive("peer", "request", &error, 1));
    assert!(matches!(failed.sync(2), ViewEffect::Refresh));
}
