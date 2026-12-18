use super::{HandlerState, handler_details, handler_state, is_push_button};
use crate::system::window::waiting_dialog::WaitingDialog;
use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_TIMEOUT};

const WINFORMS: &str = "WindowsForms10.BUTTON.app.0.21dd1fa_r8_ad1";

#[test]
fn system_and_winforms_push_buttons_are_clicked_by_message() {
    assert!(is_push_button("Button", 0x5001_0000));
    assert!(is_push_button("BUTTON", 0x5001_0001));
    assert!(is_push_button(WINFORMS, 0x5601_000B));
    assert!(is_push_button(WINFORMS, 0x5601_2F00));
    assert!(is_push_button("Button", 0x5001_000C));
    assert!(is_push_button("Button", 0x5001_000E));
}

#[test]
fn check_boxes_radio_buttons_and_group_boxes_keep_invoke() {
    assert!(!is_push_button("Button", 0x5001_0002));
    assert!(!is_push_button("Button", 0x5001_0003));
    assert!(!is_push_button("Button", 0x5001_0004));
    assert!(!is_push_button("Button", 0x5001_0007));
    assert!(!is_push_button("Button", 0x5001_0009));
}

#[test]
fn other_window_classes_keep_invoke() {
    assert!(!is_push_button("Edit", 0x5001_0000));
    assert!(!is_push_button("Chrome_WidgetWin_1", 0));
    assert!(!is_push_button("WindowsForms10.Window.8.app.0.1", 0));
    assert!(!is_push_button("Qt5QWindowIcon", 0));
}

#[test]
fn a_reply_means_the_handler_returned() {
    assert_eq!(handler_state(true, 0), Some(HandlerState::Returned));
}

#[test]
fn a_timeout_means_the_click_landed_and_the_handler_still_runs() {
    assert_eq!(
        handler_state(false, ERROR_TIMEOUT),
        Some(HandlerState::StillRunning)
    );
}

#[test]
fn any_other_failure_reached_nothing() {
    assert_eq!(handler_state(false, ERROR_ACCESS_DENIED), None);
    assert_eq!(handler_state(false, 0), None);
}

#[test]
fn an_opened_dialog_is_named_so_the_caller_acts_on_it_next() {
    let dialog = WaitingDialog {
        id: "w-77".into(),
        title: "确认删除".into(),
    };
    let details = handler_details(&HandlerState::OpenedDialog(dialog), 1_500);
    assert_eq!(details["click_handler"], "opened_dialog");
    assert_eq!(details["opened_dialog"]["window_id"], "w-77");
    assert!(
        details["note"]
            .as_str()
            .is_some_and(|note| note.contains("\"确认删除\" (w-77)"))
    );
}

#[test]
fn a_running_handler_says_the_click_must_not_be_repeated() {
    let details = handler_details(&HandlerState::StillRunning, 1_500);
    assert_eq!(details["click_handler"], "still_running");
    assert!(
        details["note"]
            .as_str()
            .is_some_and(|note| note.contains("1500 ms") && note.contains("do not click again"))
    );
}
