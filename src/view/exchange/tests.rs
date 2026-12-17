use super::*;

#[test]
fn closing_or_cancelling_removes_the_ticket_and_drops_the_result() {
    tickets::clear();
    let mut exchange = Exchange::default();
    for id in ["view/1/2", "view/2/1"] {
        assert!(tickets::reserve("peer", id).is_some());
        exchange.pending = Some((id.to_owned(), actions::INSPECT));
        exchange.receive();
        assert!(exchange.waiting());
        exchange.cancel();
        assert!(!exchange.waiting());
        assert!(tickets::poll(id).is_none());
    }
}

#[test]
fn unexpected_remote_errors_never_show_private_message_or_code() {
    let mut exchange = Exchange::default();
    let response = json!({"status":"error","code":"private-code","message":"private-content"});
    let visible = exchange.describe(actions::CLIPBOARD_WRITE, &response);
    assert!(!visible.contains("private"));
    assert!(!visible.contains("成功"));
}

#[test]
fn launch_only_references_a_valid_entry_from_the_current_catalog() {
    let mut exchange = Exchange::default();
    let result = json!({"status":"ok","value":[
        {"id":"file:///bad","name":"invalid"},
        {"id":"synra-app-../../bad","name":"invalid"},
        {"id":"synra-app-1","name":"\u{202e}Editor"},
        {"id":"synra-app-2","name":""}
    ]});
    exchange.describe(actions::APPS_LIST, &result);
    assert_eq!(
        exchange.apps,
        vec![("synra-app-1".to_owned(), "Editor".to_owned())]
    );
    let launch = exchange.command(40, "launch").ok();
    assert_eq!(
        launch,
        Some((actions::APPS_OPEN, json!({"appId":"synra-app-1"})))
    );
    assert!(exchange.command(41, "launch").is_err());
    exchange.clear();
    assert!(exchange.command(40, "launch").is_err());
}
