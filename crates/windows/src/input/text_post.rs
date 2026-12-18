//! Text for a window that draws its own fields, sent as `WM_CHAR` messages
//! to its top-level window. Nothing goes through `SendInput`, no window is
//! activated and no input method is involved, so the person keeps the
//! keyboard, the window in front stays in front, and the characters arrive
//! exactly as given, Chinese included.
//!
//! Measured 2026-12-01 with each window behind another app: the WeChat
//! desktop app, a Qt 5 window, put every character of "slipwing 后台测试 123"
//! into the chat input that held its focus, and the foreground did not move.
//! The QQ desktop app, an Electron window, ignored `WM_CHAR`, `WM_IME_CHAR` and a sent `WM_CHAR`
//! alike, before and after a posted click on its input, so Chromium windows
//! are refused before anything is sent. A thread that is not in front has no
//! keyboard focus window to ask for (`GetGUIThreadInfo` reports none), so the
//! characters go to the top-level window, and an app that routes them to its
//! own focused field takes them. A click posted to WeChat did not move its
//! focus to the input box, so the text arrives only where the app's focus
//! already is, and the caller checks the window.
//!
//! An app may bring itself to the front when text arrives, and Windows lets it
//! once the person has not touched the keyboard or mouse for a few minutes:
//! WeChat did so after 18 idle minutes. The foreground is therefore watched
//! after posting and given back as it is for a posted click (see
//! `mouse_post_keep`).

use agent_desktop_core::{
    ActionResult, ActionStep, AdapterError, Deadline, DeliverySemantics, ErrorCode,
    OperationReport, OperationTarget, ProcessIdentity, WindowInfo,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{IsHungAppWindow, PostMessageW, WM_CHAR};

use crate::actions::foreground_keep::keep_foreground;
use crate::input::elevation::ensure_target_integrity_allows_input;
use crate::input::mouse::mouse_post::{class_name, delivery_after_failure, window_process};
use crate::input::mouse::mouse_post_keep::{PostDesk, wait_for_take};
use crate::system::window::foreground_return;
use crate::system::window::waiting_dialog;
use crate::system::window::window_ops::parse_handle;

/// `WM_CHAR`'s lParam for one key press: a repeat count of 1.
const ONE_PRESS: isize = 1;

/// Whether a window of `class` is a Chromium or Electron window, which takes
/// no posted characters.
pub(crate) fn is_chromium(class: &str) -> bool {
    class.starts_with("Chrome_WidgetWin")
}

/// The characters of `text` as `WM_CHAR` sends them: one UTF-16 unit each,
/// a surrogate pair as its two halves in order.
pub(crate) fn char_units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

pub(crate) fn post_text(
    window: &WindowInfo,
    text: &str,
    deadline: Deadline,
) -> Result<OperationReport, AdapterError> {
    let top = parse_handle(&window.id);
    if top.is_null() {
        return Err(AdapterError::new(
            ErrorCode::WindowNotFound,
            format!("{} is not a window id", window.id),
        ));
    }
    let class = class_name(top);
    if is_chromium(&class) {
        return Err(chromium_refused());
    }
    if !waiting_dialog::is_enabled(top) {
        return Err(waiting_dialog::window_disabled_error(top));
    }
    ensure_target_integrity_allows_input(window_process(top))?;
    if unsafe { IsHungAppWindow(top) } != 0 {
        return Err(crate::tree::automation::unresponsive_window_error());
    }
    let desk = PostDesk {
        target_pid: window_process(top).get(),
        target_root: top as isize,
    };
    let before = foreground_return::foreground_window();
    let result = keep_foreground(&desk, || {
        let posted = post_units(top, &char_units(text), deadline)?;
        wait_for_take(&desk, before);
        Ok(ActionResult::delivered_unverified("type")
            .with_steps(vec![ActionStep::succeeded("window_messages_posted")])
            .with_details(serde_json::json!({
                "delivery": "window_messages",
                "receiver_class": class,
                "characters_posted": posted,
            })))
    })?;
    Ok(OperationReport::new(
        result,
        OperationTarget::Window {
            id: window.id.clone(),
            title: window.title.clone(),
            process: ProcessIdentity::new(
                window.pid,
                window.process_instance.clone().unwrap_or_default(),
            ),
        },
    ))
}

/// Posts each unit as a `WM_CHAR` and returns how many went out.
fn post_units(
    top: windows_sys::Win32::Foundation::HWND,
    units: &[u16],
    deadline: Deadline,
) -> Result<usize, AdapterError> {
    for (index, unit) in units.iter().enumerate() {
        if let Err(expired) = deadline.ensure_remaining() {
            return Err(expired.with_disposition(delivery_after_failure(index + 1)));
        }
        if unsafe { PostMessageW(top, WM_CHAR, usize::from(*unit), ONE_PRESS) } == 0 {
            return Err(crate::system::runtime::hresult::win32_last_error(
                "Posting a character to the window failed",
            )
            .with_disposition(delivery_after_failure(index + 1)));
        }
    }
    Ok(units.len())
}

fn chromium_refused() -> AdapterError {
    AdapterError::new(
        ErrorCode::ActionNotSupported,
        "Chromium and Electron windows take no characters sent in the background",
    )
    .with_suggestion("Typing there needs the window in front and the real keyboard; use --headed type --window-id only if the user explicitly asked for that")
    .with_disposition(DeliverySemantics::not_delivered())
}

#[cfg(test)]
#[path = "text_post_tests.rs"]
mod tests;
