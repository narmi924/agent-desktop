//! `type --window-id ID --post`: text for a window that draws its own fields,
//! sent to it as character messages. The window stays where it is and the
//! keyboard stays with the person, so no `--headed` is needed. Only an app
//! that acts on posted characters responds, and nothing reads the text back,
//! so the reply is `delivered_unverified` and the caller checks the window.
//!
//! A line break is refused: a posted line break is the Enter key, and in a
//! chat window Enter sends.

use super::operation_response::operation_response;
use crate::{AppError, PlatformAdapter};
use serde_json::{Value, json};

/// The most characters one posted text carries. A window's message queue
/// holds 10,000 messages, and each character is one.
pub const MAX_POSTED_CHARS: usize = 2_000;

pub fn execute(
    window_id: &str,
    text: &str,
    adapter: &dyn PlatformAdapter,
) -> Result<Value, AppError> {
    check_text(text)?;
    let lease = crate::commands::helpers::acquire_interaction_lease(adapter)?;
    let window = crate::snapshot::resolve_window(adapter, None, Some(window_id), lease.deadline())?;
    let report = adapter.post_text(&window, text, &lease)?;
    operation_response(
        &report,
        json!({ "window": window.id, "characters": text.chars().count() }),
    )
}

/// Refuses text that cannot be posted before anything is sent.
pub(crate) fn check_text(text: &str) -> Result<(), AppError> {
    if text.is_empty() {
        return Err(AppError::invalid_input("type text is missing"));
    }
    if text.chars().count() > MAX_POSTED_CHARS {
        return Err(AppError::invalid_input(format!(
            "Posted text is limited to {MAX_POSTED_CHARS} characters; send it in parts"
        )));
    }
    if text.contains(['\r', '\n']) {
        return Err(AppError::invalid_input_with_suggestion(
            "The text has a line break, and a posted line break is the Enter key, which sends in a chat window",
            "Post the text without line breaks.",
        ));
    }
    Ok(())
}

#[cfg(test)]
#[path = "type_text_post_tests.rs"]
mod tests;
