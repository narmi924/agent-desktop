//! Clicks a push button that is its own window by sending it `BM_CLICK`.
//!
//! UI Automation's Invoke on a Win32 or WinForms push button does not return
//! until the button's click handler does. A handler that opens a modal
//! dialog holds Invoke until the dialog closes. Measured 2026-12-01 against
//! a WinForms button that calls `ShowDialog`: Invoke ended in
//! `UIA_E_TIMEOUT` after 22 s, and while the dialog stayed open the
//! application answered no UI Automation request, so the dialog could not be
//! read either. `BM_CLICK` sent to the same button opened the dialog at
//! once, the dialog read in under a second, and the foreground did not move.
//! The same held for a system-drawn button and for a button inside the
//! dialog, none of them ever activated.
//!
//! The message is sent, with a bound, from a helper thread while this one
//! watches the button's top-level window. A reply means the click handler ran
//! to its end. The window turning disabled with an enabled popup means the
//! click opened that dialog, and the answer comes at once. No reply inside
//! the bound means the handler is still running. Windows does not withdraw a
//! sent message when the sender stops waiting, so in the last two cases the
//! click was delivered and must not be sent again. A hung window, a disabled
//! button and a button whose window already waits for a dialog are refused
//! before anything is sent. Every other control keeps the Invoke chain.

use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use agent_desktop_core::{
    Action, ActionResult, AdapterError, Deadline, DeliverySemantics, ErrorCode,
};
use windows_sys::Win32::Foundation::{ERROR_TIMEOUT, GetLastError, HWND};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BM_CLICK, GA_ROOT, GWL_STYLE, GetAncestor, GetWindowLongW, IsHungAppWindow, IsWindowVisible,
    SMTO_ABORTIFHUNG, SMTO_NORMAL, SendMessageTimeoutW,
};

use crate::actions::chain::{DeliveryOutcome, build_step};
use crate::input::elevation::ensure_target_integrity_allows_input;
use crate::input::mouse::mouse_post::{class_name, window_process};
use crate::system::window::waiting_dialog::{self, WaitingDialog};
use crate::tree::element::UIAElement;

pub(crate) const NATIVE_CLICK_LABEL: &str = "Button.BM_CLICK";

const HANDLER_WAIT_MS: u64 = 1_500;
const DIALOG_POLL: Duration = Duration::from_millis(40);
const BS_TYPEMASK: u32 = 0x000F;
const PUSH_TYPES: [u32; 7] = [0x0, 0x1, 0xB, 0xC, 0xD, 0xE, 0xF];

/// How a sent click ended for the sender.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum HandlerState {
    Returned,
    OpenedDialog(WaitingDialog),
    StillRunning,
}

/// Whether a window of `class` with window style `style` is a push button
/// that `BM_CLICK` clicks: the system `Button` class or a WinForms button,
/// of the push, default push, owner-drawn, split or command-link type.
/// Check boxes, radio buttons and group boxes share the class and are left
/// to the Invoke chain.
pub(crate) fn is_push_button(class: &str, style: u32) -> bool {
    let class = class.to_ascii_lowercase();
    let button_class =
        class == "button" || (class.starts_with("windowsforms") && class.contains(".button."));
    button_class && PUSH_TYPES.contains(&(style & BS_TYPEMASK))
}

/// What `SendMessageTimeoutW`'s result and last error say about the click:
/// `None` when nothing reached the button.
pub(crate) fn handler_state(answered: bool, last_error: u32) -> Option<HandlerState> {
    if answered {
        Some(HandlerState::Returned)
    } else if last_error == ERROR_TIMEOUT {
        Some(HandlerState::StillRunning)
    } else {
        None
    }
}

/// The push button window `element` is, when this module clicks it.
pub(crate) fn push_button_window(element: &UIAElement) -> Option<HWND> {
    let handle: isize = element.0.get_native_window_handle().ok()?.into();
    if handle == 0 {
        return None;
    }
    let window = handle as HWND;
    let visible = unsafe { IsWindowVisible(window) != 0 };
    let style = unsafe { GetWindowLongW(window, GWL_STYLE) } as u32;
    (visible && is_push_button(&class_name(window), style)).then_some(window)
}

/// Clicks `button` with `BM_CLICK`. `Ok(None)` when the message did not
/// reach it, so the caller may try the Invoke chain instead.
pub(crate) fn click(
    button: HWND,
    deadline: Deadline,
) -> Result<Option<ActionResult>, AdapterError> {
    deadline.ensure_remaining()?;
    let top = unsafe { GetAncestor(button, GA_ROOT) };
    let top = if top.is_null() { button } else { top };
    if !waiting_dialog::is_enabled(top) {
        return Err(waiting_dialog::window_disabled_error(top));
    }
    if unsafe { IsWindowEnabled(button) } == 0 {
        return Err(button_disabled());
    }
    ensure_target_integrity_allows_input(window_process(button))?;
    if unsafe { IsHungAppWindow(top) } != 0 {
        return Err(crate::tree::automation::unresponsive_window_error());
    }
    let wait = deadline.remaining_ms().clamp(1, HANDLER_WAIT_MS);
    Ok(send_watching(button, top, wait).map(|state| clicked(state, wait)))
}

fn send_click(button: HWND, wait_ms: u64) -> (bool, u32) {
    let mut answer: usize = 0;
    let answered = unsafe {
        SendMessageTimeoutW(
            button,
            BM_CLICK,
            0,
            0,
            SMTO_NORMAL | SMTO_ABORTIFHUNG,
            u32::try_from(wait_ms).unwrap_or(u32::MAX),
            &mut answer,
        )
    } != 0;
    let last_error = if answered {
        0
    } else {
        unsafe { GetLastError() }
    };
    (answered, last_error)
}

/// Sends the click from a helper thread and answers as soon as the handler
/// returns or `top` starts waiting for a dialog the click opened.
fn send_watching(button: HWND, top: HWND, wait_ms: u64) -> Option<HandlerState> {
    let (sender, reply) = mpsc::channel();
    let target = button as usize;
    let spawned = std::thread::Builder::new()
        .name("button-click".into())
        .spawn(move || {
            let _ = sender.send(send_click(target as HWND, wait_ms));
        });
    if spawned.is_err() {
        let (answered, error) = send_click(button, wait_ms);
        return handler_state(answered, error);
    }
    let started = Instant::now();
    let limit = Duration::from_millis(wait_ms) + DIALOG_POLL * 5;
    loop {
        match reply.recv_timeout(DIALOG_POLL) {
            Ok((answered, error)) => return handler_state(answered, error),
            Err(RecvTimeoutError::Disconnected) => return Some(HandlerState::StillRunning),
            Err(RecvTimeoutError::Timeout) => {
                if let Some(dialog) = waiting_dialog::waiting_dialog(top) {
                    return Some(HandlerState::OpenedDialog(dialog));
                }
                if started.elapsed() >= limit {
                    return Some(HandlerState::StillRunning);
                }
            }
        }
    }
}

fn clicked(state: HandlerState, wait_ms: u64) -> ActionResult {
    let step = build_step(NATIVE_CLICK_LABEL, DeliveryOutcome::DeliveredUnverified);
    let result = ActionResult::from_execution(&Action::Click, vec![step]);
    result.with_details(handler_details(&state, wait_ms))
}

pub(crate) fn handler_details(state: &HandlerState, wait_ms: u64) -> serde_json::Value {
    match state {
        HandlerState::Returned => serde_json::json!({ "click_handler": "returned" }),
        HandlerState::OpenedDialog(dialog) => serde_json::json!({
            "click_handler": "opened_dialog",
            "opened_dialog": { "window_id": dialog.id, "title": dialog.title },
            "note": format!(
                "The click opened the dialog \"{}\" ({}); act on that window next. Do not click again.",
                dialog.title, dialog.id
            ),
        }),
        HandlerState::StillRunning => serde_json::json!({
            "click_handler": "still_running",
            "note": format!(
                "The button's handler had not returned after {wait_ms} ms. The click was delivered; read the window before deciding anything, and do not click again."
            ),
        }),
    }
}

fn button_disabled() -> AdapterError {
    AdapterError::new(
        ErrorCode::ActionNotSupported,
        "The button is disabled, so it takes no clicks",
    )
    .with_suggestion("Read the window again; something it needs first may be missing")
    .with_disposition(DeliverySemantics::not_delivered())
}

#[cfg(test)]
#[path = "native_button_tests.rs"]
mod tests;
