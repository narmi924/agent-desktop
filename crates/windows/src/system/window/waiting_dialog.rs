//! The dialog a disabled window waits for.
//!
//! A window that opened a modal dialog stays disabled until the dialog
//! closes, and input sent to it meanwhile is lost or, for a message sent
//! straight to one of its buttons, acts behind the dialog's back. Windows
//! names the enabled popup a window owns through `GW_ENABLEDPOPUP`, which is
//! the dialog to act on instead, so a refusal can say which window that is.

use agent_desktop_core::{AdapterError, DeliverySemantics, ErrorCode};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GW_ENABLEDPOPUP, GetWindow, GetWindowTextLengthW, GetWindowTextW, IsWindowVisible,
};

const MAX_TITLE: i32 = 512;

/// The window a disabled window waits for: its id as `list-windows` prints
/// it and its title.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WaitingDialog {
    pub(crate) id: String,
    pub(crate) title: String,
}

/// Whether `top` takes input at all.
pub(crate) fn is_enabled(top: HWND) -> bool {
    unsafe { IsWindowEnabled(top) != 0 }
}

/// The dialog `top` waits for, when `top` is disabled and owns a visible,
/// enabled popup.
pub(crate) fn waiting_dialog(top: HWND) -> Option<WaitingDialog> {
    if is_enabled(top) {
        return None;
    }
    let popup = unsafe { GetWindow(top, GW_ENABLEDPOPUP) };
    if popup.is_null() || popup == top || unsafe { IsWindowVisible(popup) } == 0 {
        return None;
    }
    Some(WaitingDialog {
        id: format!("w-{}", popup as usize),
        title: window_title(popup),
    })
}

fn window_title(window: HWND) -> String {
    let length = unsafe { GetWindowTextLengthW(window) }.clamp(0, MAX_TITLE);
    let mut buffer = vec![0u16; usize::try_from(length).unwrap_or(0) + 1];
    let read = unsafe { GetWindowTextW(window, buffer.as_mut_ptr(), length + 1) };
    String::from_utf16_lossy(&buffer[..usize::try_from(read.max(0)).unwrap_or(0)])
}

/// The refusal for input to a disabled window, naming the dialog it waits
/// for when there is one. Nothing was sent.
pub(crate) fn window_disabled_error(top: HWND) -> AdapterError {
    disabled_error(waiting_dialog(top).as_ref())
}

pub(crate) fn disabled_error(dialog: Option<&WaitingDialog>) -> AdapterError {
    let error = match dialog {
        Some(dialog) => AdapterError::new(
            ErrorCode::ActionNotSupported,
            format!(
                "The window waits for the dialog \"{}\" ({}) it opened, so it takes no input until that dialog closes",
                dialog.title, dialog.id
            ),
        )
        .with_suggestion(format!("Act on the dialog {} first", dialog.id))
        .with_details(serde_json::json!({
            "waiting_for": { "window_id": dialog.id, "title": dialog.title },
        })),
        None => AdapterError::new(
            ErrorCode::ActionNotSupported,
            "The window is disabled, so it takes no input; it usually waits for a dialog it opened",
        )
        .with_suggestion("Act on the dialog the window waits for"),
    };
    error.with_disposition(DeliverySemantics::not_delivered())
}

#[cfg(test)]
#[path = "waiting_dialog_tests.rs"]
mod tests;
