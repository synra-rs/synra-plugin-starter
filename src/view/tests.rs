use super::*;
use devices::{Computer, Picker};

fn computer(n: usize, online: bool) -> Computer {
    Computer {
        id: format!("id-{n}"),
        name: "Same name".to_owned(),
        kind: synra_plugin_sdk::DeviceKind::Desktop,
        platform: synra_plugin_sdk::DevicePlatform::Desktop,
        online,
    }
}

fn page() -> Page {
    Page::new(ViewContext {
        id: 11,
        entry: "starter".into(),
        dark: true,
        language: "zh-CN".into(),
    })
}

fn click(node: u32, request: u64) -> Interaction {
    Interaction {
        id: 11,
        node,
        request,
        binding: "select".into(),
        input: ViewInput::Press,
    }
}

#[test]
fn reordering_never_changes_the_selected_id_and_disconnect_requires_reselection() {
    let mut p = page();
    p.devices
        .update(Ok(vec![computer(1, true), computer(2, true)]));
    assert!(p.devices.targets.online().is_none());
    assert!(p.interact(click(11, 1)).is_ok());
    assert!(p.interact(click(10, 1)).is_err());
    assert!(
        !p.devices
            .update(Ok(vec![computer(2, true), computer(1, true)]))
    );
    assert_eq!(
        p.devices.targets.online().map(|d| d.id.as_str()),
        Some("id-2")
    );
    assert!(
        p.devices
            .update(Ok(vec![computer(2, false), computer(1, true)]))
    );
    assert!(p.interact(click(10, 2)).is_err());
    p.devices
        .update(Ok(vec![computer(1, true), computer(2, true)]));
    assert!(p.devices.targets.online().is_none());
}

#[test]
fn only_the_visible_page_can_select_a_device() {
    let mut picker = Picker::default();
    picker.update(Ok((0..9).map(|i| computer(i, true)).collect()));
    assert!(picker.select(16).is_err());
    assert!(picker.targets.turn(true).is_ok());
    assert!(picker.select(12).is_ok());
    assert_eq!(picker.targets.online().map(|d| d.id.as_str()), Some("id-8"));
    assert!(picker.targets.turn(true).is_err());
    assert!(picker.update(Err("denied")));
    assert!(picker.targets.visible().is_empty());
    assert_eq!(picker.message, Some("denied"));
    picker.update(Ok(vec![]));
    assert_ne!(picker.message, Some("denied"));
}

#[test]
fn foreign_or_unbound_interactions_do_not_send() {
    let mut p = page();
    p.devices.update(Ok(vec![computer(1, true)]));
    let mut event = click(10, 1);
    event.id = 12;
    assert!(p.interact(event).is_err());
    assert!(p.interact(click(10, 1)).is_ok());
    let mut event = click(30, 2);
    event.binding = "launch".into();
    assert!(p.interact(event).is_err());
    assert!(p.interact(click(40, 3)).is_err());
    let mut event = click(10, 4);
    event.input = ViewInput::Attachment("unrequested".into());
    assert!(p.interact(event).is_err());
    assert!(!p.exchange.waiting());
}

#[test]
fn untrusted_labels_cannot_break_host_text_rules() {
    assert_eq!(label("  \u{202e}A\nB\u{2069}", 18), "AB");
    assert!(label(&"🦀".repeat(400), 24).len() <= 96);
}

#[test]
fn change_target_retires_an_old_operation_and_hides_submenus() {
    let mut p = page();
    p.devices
        .update(Ok(vec![computer(1, true), computer(2, true)]));
    assert!(p.interact(click(10, 1)).is_ok());
    let action = |node, request, binding: &str| Interaction {
        binding: binding.to_owned(),
        ..click(node, request)
    };
    assert!(p.interact(action(32, 2, "docs")).is_err());
    assert!(p.interact(action(23, 3, "links")).is_ok());
    p.exchange.message = "previous peer".to_owned();
    assert!(p.interact(action(18, 4, "change")).is_ok());
    assert!(p.devices.targets.online().is_none());
    assert!(p.exchange.message.is_empty());
    assert!(p.interact(click(11, 5)).is_ok());
    assert!(p.interact(action(32, 6, "docs")).is_err());
    assert!(p.menu == Menu::Main);
}

#[test]
fn submissions_require_a_current_request_and_the_visible_field() {
    let mut p = page();
    p.devices.update(Ok(vec![Computer {
        id: "11111111-1111-4111-8111-111111111111".into(),
        ..computer(1, true)
    }]));
    let submit = |request, text: &str| Interaction {
        binding: "openCustom".into(),
        input: ViewInput::Submitted(text.into()),
        ..click(26, request)
    };
    assert!(p.interact(click(10, 1)).is_ok());
    assert!(matches!(
        p.interact(submit(2, "https://example.org")),
        Err(ViewError::Rejected)
    ));
    assert!(
        p.interact(Interaction {
            binding: "links".into(),
            ..click(23, 3)
        })
        .is_ok()
    );
    assert!(matches!(
        p.interact(submit(3, "https://example.org")),
        Err(ViewError::Stale)
    ));
    assert!(p.interact(submit(4, &"界".repeat(683))).is_err());
    assert!(p.interact(submit(5, "file:///private")).is_ok());
    assert!(p.exchange.message.contains("内容无效"));
    assert!(!p.exchange.waiting());
}
