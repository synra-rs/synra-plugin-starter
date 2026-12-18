use super::*;

#[test]
fn review_deadline_does_not_extend_other_requests() -> Result<(), &'static str> {
    clear();
    let link = reserve_review("peer", "link").ok_or("link")?;
    let copy = reserve_review("peer", "copy").ok_or("copy")?;
    let plain = reserve("peer", "plain").ok_or("plain")?;
    env::advance(30_000);
    assert!(!deliver("peer", &plain, json!({"status":"ok"})));
    assert!(deliver("peer", &copy, json!({"status":"ok"})));
    env::advance(10_000);
    assert!(!deliver("peer", &link, json!({"status":"ok"})));
    Ok(())
}

#[test]
fn timeout_is_terminal_even_if_the_local_key_is_reused() -> Result<(), &'static str> {
    clear();
    let first = reserve("peer", "original").ok_or("reservation")?;
    env::advance(WAIT_MS - 1);
    assert_eq!(
        poll("original"),
        Some(json!({"status":"pending","requestId":"original"}))
    );
    env::advance(1);
    let result = json!({"status":"ok"});
    assert!(!deliver("peer", &first, result.clone()));
    assert_eq!(
        poll("original"),
        Some(json!({"status":"error","requestId":"original","code":"timeout"}))
    );
    assert_eq!(poll("original"), None);
    let second = reserve("peer", "original").ok_or("reuse")?;
    assert_ne!(first, second);
    assert!(!deliver("peer", &first, result.clone()));
    assert!(!deliver("peer", "original", result.clone()));
    assert!(deliver("peer", &second, result));
    assert_eq!(
        poll("original"),
        Some(json!({"status":"ok","requestId":"original"}))
    );
    Ok(())
}

#[test]
fn an_on_time_reply_survives_suspension_and_out_of_order_delivery() -> Result<(), &'static str> {
    clear();
    let a = reserve("peer", "a").ok_or("first")?;
    let b = reserve("peer", "b").ok_or("second")?;
    env::advance(WAIT_MS - 1);
    assert!(deliver("peer", &b, json!({"status":"ok","value":2})));
    assert!(deliver(
        "peer",
        &a,
        json!({"status":"error","code":"unavailable"})
    ));
    env::advance(10_000);
    assert_eq!(
        poll("a"),
        Some(json!({"status":"error","code":"unavailable","requestId":"a"}))
    );
    assert_eq!(
        poll("b"),
        Some(json!({"status":"ok","value":2,"requestId":"b"}))
    );
    Ok(())
}
