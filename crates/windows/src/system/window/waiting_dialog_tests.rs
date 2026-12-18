use super::{WaitingDialog, disabled_error};
use agent_desktop_core::{DeliverySemantics, ErrorCode};

#[test]
fn a_known_dialog_is_named_with_its_id() {
    let dialog = WaitingDialog {
        id: "w-4242".into(),
        title: "另存为".into(),
    };
    let error = disabled_error(Some(&dialog));
    assert_eq!(error.code, ErrorCode::ActionNotSupported);
    assert!(error.message.contains("\"另存为\" (w-4242)"));
    assert_eq!(
        error.details,
        Some(serde_json::json!({ "waiting_for": { "window_id": "w-4242", "title": "另存为" } }))
    );
    assert_eq!(error.disposition, DeliverySemantics::not_delivered());
}

#[test]
fn without_a_dialog_the_refusal_still_says_nothing_was_sent() {
    let error = disabled_error(None);
    assert!(error.message.contains("disabled"));
    assert_eq!(error.details, None);
    assert_eq!(error.disposition, DeliverySemantics::not_delivered());
}
