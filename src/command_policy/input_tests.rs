//! Input this build adds: nothing headed while the screen is locked, and posted
//! clicks and text that keep the cursor and keyboard with the person.

use super::*;

struct LockedScreen(Result<bool, AdapterError>);

impl agent_desktop_core::ObservationOps for LockedScreen {}
impl agent_desktop_core::ActionOps for LockedScreen {}
impl agent_desktop_core::SystemOps for LockedScreen {}

impl agent_desktop_core::InputOps for LockedScreen {
    fn input_locked(&self) -> Result<bool, AdapterError> {
        self.0.clone()
    }
}

#[test]
fn a_headed_change_is_refused_while_the_screen_is_locked_and_nothing_else_is() {
    let locked = LockedScreen(Ok(true));
    let err = refuse_input_while_locked(&click(VALID_REF_ID), true, &locked).unwrap_err();
    let AppError::Adapter(err) = err else {
        panic!("expected an adapter error");
    };
    assert_eq!(err.code, ErrorCode::PolicyDenied);
    assert!(err.message.contains("locked"));
    assert!(refuse_input_while_locked(&click(VALID_REF_ID), false, &locked).is_ok());
    assert!(refuse_input_while_locked(&Commands::Status, true, &locked).is_ok());
    assert!(
        refuse_input_while_locked(&click(VALID_REF_ID), true, &LockedScreen(Ok(false))).is_ok()
    );
    let unknown = LockedScreen(Err(AdapterError::not_supported("lock state")));
    assert!(refuse_input_while_locked(&click(VALID_REF_ID), true, &unknown).is_ok());
}

fn mouse_click(args: serde_json::Value) -> Commands {
    Commands::MouseClick(serde_json::from_value(args).unwrap())
}

#[test]
fn a_posted_click_needs_a_captured_image_and_no_held_keys_also_from_a_batch() {
    let posted = |extra: serde_json::Value| {
        let mut args = serde_json::json!({ "xy": "5,6", "post": true, "frame": "shot.png" });
        args.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        mouse_click(args)
    };
    assert!(validate_args(&posted(serde_json::json!({}))).is_ok());
    for refused in [
        serde_json::json!({ "frame": null }),
        serde_json::json!({ "modifiers": ["shift"] }),
        serde_json::json!({ "hold_ms": 500 }),
        serde_json::json!({ "page_refs": ["@s1:e1", "@s1:e2"] }),
    ] {
        let err = validate_args(&posted(refused.clone())).unwrap_err();
        assert_eq!(err.code(), "INVALID_ARGS", "{refused}");
    }
    let unposted = mouse_click(serde_json::json!({ "xy": "5,6", "modifiers": ["shift"] }));
    assert!(validate_args(&unposted).is_ok());
}

#[test]
fn a_posted_click_is_a_background_action_that_the_locked_screen_does_not_stop() {
    let locked = LockedScreen(Ok(true));
    let posted = mouse_click(serde_json::json!({ "xy": "5,6", "post": true, "frame": "shot.png" }));
    assert!(refuse_input_while_locked(&posted, false, &locked).is_ok());
    assert!(
        refuse_input_while_locked(&posted, true, &locked).is_err(),
        "with --headed it is held to the rule for every headed change"
    );
}

fn type_command(args: serde_json::Value) -> Commands {
    Commands::Type(serde_json::from_value(args).unwrap())
}

#[test]
fn posted_text_needs_a_window_and_nothing_that_paces_or_places_it_also_from_a_batch() {
    let posted = |extra: serde_json::Value| {
        let mut args = serde_json::json!({ "window_id": "w-1", "text": "你好", "post": true });
        args.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        type_command(args)
    };
    assert!(validate_args(&posted(serde_json::json!({}))).is_ok());
    for refused in [
        serde_json::json!({ "window_id": null, "ref_id": VALID_REF_ID }),
        serde_json::json!({ "interval_ms": 20 }),
        serde_json::json!({ "at": "end" }),
        serde_json::json!({ "entry_mode": "multiline" }),
    ] {
        let err = validate_args(&posted(refused.clone())).unwrap_err();
        assert_eq!(err.code(), "INVALID_ARGS", "{refused}");
    }
}
