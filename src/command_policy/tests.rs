use super::*;
use crate::cli::Commands;
use crate::cli_args::{
    RefArgs, ScreenshotArgs, SnapshotArgs, WindowScope, snapshot_tree::SnapshotTreeArgs,
};
use agent_desktop_core::{PermissionReport, PermissionState};

const VALID_REF_ID: &str = "@s8f3k2p9:e1";

fn click(ref_id: &str) -> Commands {
    Commands::Click(crate::cli_args::actions::ClickArgs {
        target: RefArgs {
            ref_id: ref_id.into(),
            timeout_ms: 5000,
        },
        selected_tab: None,
    })
}

#[test]
fn permission_report_is_collected_only_for_permission_consumers() {
    let status = Commands::Status;
    let list_displays = Commands::ListDisplays;
    let batch = Commands::Batch(crate::cli_args::batch::BatchArgs {
        commands_json: "[]".into(),
        stop_on_error: false,
        timeout_ms: 1,
    });
    let open_system_surface =
        Commands::OpenSystemSurface(crate::cli_args::system::OpenSystemSurfaceArgs {
            surface: crate::cli_args::Surface::ActionCenter,
        });

    assert!(requires_permission_report(&status));
    assert!(requires_permission_report(&batch));
    assert!(requires_permission_report(&open_system_surface));
    assert!(!requires_permission_report(&list_displays));
}

#[test]
fn unknown_permission_does_not_mask_platform_errors() {
    let report = PermissionReport::default();
    let command = Commands::Screenshot(ScreenshotArgs {
        scope: WindowScope {
            app: None,
            window_id: None,
        },
        screen: None,
        output_path: None,
        region: None,
    });

    assert!(preflight(&command, &report).is_ok());
}

#[test]
fn screen_recording_denial_is_preflighted() {
    let report = PermissionReport {
        accessibility: PermissionState::Granted,
        screen_recording: PermissionState::Denied {
            suggestion: "grant screen recording".into(),
        },
        automation: PermissionState::NotRequired,
    };
    let command = Commands::Screenshot(ScreenshotArgs {
        scope: WindowScope {
            app: None,
            window_id: None,
        },
        screen: None,
        output_path: None,
        region: None,
    });

    let err = preflight(&command, &report).expect_err("denied screen capture fails");

    assert_eq!(err.code(), "PERM_DENIED");
}

#[test]
fn accessibility_denial_is_preflighted_for_ax_commands() {
    let report = PermissionReport {
        accessibility: PermissionState::Denied {
            suggestion: "grant accessibility".into(),
        },
        screen_recording: PermissionState::Granted,
        automation: PermissionState::NotRequired,
    };
    let command = click(VALID_REF_ID);

    let err = preflight(&command, &report).expect_err("denied accessibility fails");

    assert_eq!(err.code(), "PERM_DENIED");
    assert_eq!(err.suggestion(), Some("grant accessibility"));
}

#[test]
fn invalid_ref_args_are_rejected_before_permission_preflight() {
    let report = PermissionReport {
        accessibility: PermissionState::Denied {
            suggestion: "grant accessibility".into(),
        },
        screen_recording: PermissionState::Granted,
        automation: PermissionState::NotRequired,
    };
    let command = click("bad-ref");

    let err = preflight(&command, &report).expect_err("invalid ref fails first");

    assert_eq!(err.code(), "INVALID_ARGS");
}

#[test]
fn invalid_snapshot_root_is_rejected_before_permission_preflight() {
    let report = PermissionReport {
        accessibility: PermissionState::Denied {
            suggestion: "grant accessibility".into(),
        },
        screen_recording: PermissionState::Granted,
        automation: PermissionState::NotRequired,
    };
    let command = Commands::Snapshot(SnapshotArgs {
        scope: WindowScope {
            app: None,
            window_id: None,
        },
        tree: SnapshotTreeArgs {
            max_depth: 10,
            include_bounds: false,
            interactive_only: false,
            compact: false,
            skeleton: false,
        },
        surface: crate::cli_args::Surface::Window,
        root: Some("bad-root".into()),
        timeout_ms: None,
        force_electron_a11y: false,
        since: None,
    });

    let err = preflight(&command, &report).expect_err("invalid root fails first");

    assert_eq!(err.code(), "INVALID_ARGS");
}

#[test]
fn notification_identity_is_required_before_permission_preflight() {
    let report = PermissionReport {
        accessibility: PermissionState::Denied {
            suggestion: "grant accessibility".into(),
        },
        screen_recording: PermissionState::Granted,
        automation: PermissionState::NotRequired,
    };
    let command =
        Commands::NotificationAction(crate::cli_args::notifications::NotificationActionCliArgs {
            index: 1,
            action: "Reply".into(),
            expected_app: None,
            expected_title: None,
        });

    let error = preflight(&command, &report).unwrap_err();

    assert_eq!(error.code(), "INVALID_ARGS");
}

#[test]
fn dismiss_notification_identity_is_required_before_permission_preflight() {
    let report = PermissionReport {
        accessibility: PermissionState::Denied {
            suggestion: "grant accessibility".into(),
        },
        screen_recording: PermissionState::Granted,
        automation: PermissionState::NotRequired,
    };
    for (expected_app, expected_title) in [(None, None), (Some(String::new()), None)] {
        let command = Commands::DismissNotification(
            crate::cli_args::notifications::DismissNotificationCliArgs {
                index: 1,
                app: None,
                expected_app,
                expected_title,
            },
        );

        let error = preflight(&command, &report).expect_err("identity fails before permission");

        assert_eq!(error.code(), "INVALID_ARGS");
        assert!(error.to_string().contains("--expected-app"));
    }
}

#[test]
fn trace_show_passes_preflight_with_permissions_denied() {
    let report = PermissionReport {
        accessibility: PermissionState::Denied {
            suggestion: "denied".into(),
        },
        screen_recording: PermissionState::Denied {
            suggestion: "denied".into(),
        },
        automation: PermissionState::Denied {
            suggestion: "denied".into(),
        },
    };
    let command = Commands::Trace(crate::cli_args::trace::TraceArgs {
        action: crate::cli_args::trace::TraceAction::Show(crate::cli_args::trace::TraceShowArgs {
            limit: 500,
            event: None,
        }),
    });
    assert!(preflight(&command, &report).is_ok());
}

#[test]
fn a_multi_agent_desktop_action_needs_an_agent_id_on_every_platform() {
    let click = click(VALID_REF_ID);

    assert!(agent_id_missing(&click, true, None));
    assert!(!agent_id_missing(&click, true, Some("agent-a")));
    assert!(!agent_id_missing(&click, false, None));
    assert!(!agent_id_missing(&Commands::Status, true, None));
}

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
    let report = PermissionReport::default();
    let posted = |extra: serde_json::Value| {
        let mut args = serde_json::json!({ "xy": "5,6", "post": true, "frame": "shot.png" });
        args.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        mouse_click(args)
    };
    assert!(preflight(&posted(serde_json::json!({})), &report).is_ok());
    for refused in [
        serde_json::json!({ "frame": null }),
        serde_json::json!({ "modifiers": ["shift"] }),
        serde_json::json!({ "hold_ms": 500 }),
        serde_json::json!({ "page_refs": ["@s1:e1", "@s1:e2"] }),
    ] {
        let err = preflight(&posted(refused.clone()), &report).unwrap_err();
        assert_eq!(err.code(), "INVALID_ARGS", "{refused}");
    }
    let unposted = mouse_click(serde_json::json!({ "xy": "5,6", "modifiers": ["shift"] }));
    assert!(preflight(&unposted, &report).is_ok());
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
    let report = PermissionReport::default();
    let posted = |extra: serde_json::Value| {
        let mut args = serde_json::json!({ "window_id": "w-1", "text": "你好", "post": true });
        args.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        type_command(args)
    };
    assert!(preflight(&posted(serde_json::json!({})), &report).is_ok());
    for refused in [
        serde_json::json!({ "window_id": null, "ref_id": VALID_REF_ID }),
        serde_json::json!({ "interval_ms": 20 }),
        serde_json::json!({ "at": "end" }),
        serde_json::json!({ "entry_mode": "multiline" }),
    ] {
        let err = preflight(&posted(refused.clone()), &report).unwrap_err();
        assert_eq!(err.code(), "INVALID_ARGS", "{refused}");
    }
}
