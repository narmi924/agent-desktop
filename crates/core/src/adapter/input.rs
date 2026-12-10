use crate::{
    AdapterError, ClipboardContent, ClipboardFormat, Deadline, DragParams, InteractionLease,
    InteractionPolicy, KeyCombo, MouseEvent, OperationReport,
};

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WindowFrame {
    pub window: crate::WindowInfo,
    pub width: u32,
    pub height: u32,
    pub scale: f64,
    #[serde(default)]
    pub region: Option<[u32; 4]>,
}

/// `get_clipboard`/`set_clipboard` were removed pre-1.0 in favor of
/// `get_clipboard_content`/`set_clipboard_content`; the C ABI
/// (`ad_get_clipboard`/`ad_set_clipboard`) is unaffected.
pub trait InputOps: Send + Sync {
    /// The reason physical pointer delivery cannot happen in this session, if
    /// it cannot. Commands that would aim a cursor ask before any geometry or
    /// actionability work, so a session without pointer input answers at once
    /// instead of spending its wait budget on a gesture it can never send.
    fn physical_pointer_refusal(&self) -> Option<AdapterError> {
        None
    }

    /// Whether a headed keyboard delivery needs the target window activated
    /// first. An adapter whose keys can be delivered without activating
    /// another window (a Wayland session, where the compositor refuses client
    /// activation) answers false, so core skips a window focus the session
    /// cannot grant.
    fn keyboard_needs_window_activation(&self) -> bool {
        true
    }

    fn mouse_event(
        &self,
        _event: MouseEvent,
        _lease: &InteractionLease,
    ) -> Result<OperationReport, AdapterError> {
        Err(AdapterError::not_supported("mouse_event"))
    }

    fn pointer_in_window(
        &self,
        _event: MouseEvent,
        _window: &str,
        _lease: &InteractionLease,
    ) -> Result<OperationReport, AdapterError> {
        Err(AdapterError::not_supported(
            "pointer input in a captured window",
        ))
    }

    /// A click in a captured window whose press lasts `hold_ms`, for
    /// human-like input. An adapter that cannot hold sends a plain click.
    fn pointer_click_held_in_window(
        &self,
        event: MouseEvent,
        _hold_ms: u64,
        window: &str,
        lease: &InteractionLease,
    ) -> Result<OperationReport, AdapterError> {
        self.pointer_in_window(event, window, lease)
    }

    fn frame_screen_point(
        &self,
        _frame: &WindowFrame,
        _local: &crate::Point,
        _deadline: crate::Deadline,
    ) -> Result<crate::Point, AdapterError> {
        Err(AdapterError::not_supported("frame coordinates"))
    }

    /// Where a point of a captured window is on the screen now, in physical
    /// pixels, whether or not another window covers it.
    fn frame_window_point(
        &self,
        _frame: &WindowFrame,
        _local: &crate::Point,
        _deadline: crate::Deadline,
    ) -> Result<crate::Point, AdapterError> {
        Err(AdapterError::not_supported("frame coordinates"))
    }

    fn frame_patch_matches(
        &self,
        _frame: &WindowFrame,
        _image: &[u8],
        _local: &crate::Point,
        _deadline: crate::Deadline,
    ) -> Result<bool, AdapterError> {
        Err(AdapterError::not_supported("frame comparison"))
    }

    /// Cuts `region` (`[x, y, width, height]` in the image's pixels) out of a
    /// screenshot, for a reading or a picture of one part of a window.
    fn crop_screenshot(
        &self,
        _image: crate::ImageBuffer,
        _region: [u32; 4],
        _deadline: crate::Deadline,
    ) -> Result<crate::ImageBuffer, AdapterError> {
        Err(AdapterError::not_supported("crop_screenshot"))
    }

    /// Clicks a point of a captured window by posting window messages to the
    /// window under that point. The cursor stays where it is and no window is
    /// brought forward, so only an app that acts on posted mouse messages
    /// responds. Nothing reads the effect back.
    fn post_click_in_frame(
        &self,
        _frame: &WindowFrame,
        _local: &crate::Point,
        _event: &MouseEvent,
        _lease: &InteractionLease,
    ) -> Result<OperationReport, AdapterError> {
        Err(AdapterError::not_supported("posted clicks"))
    }

    /// Sends text to a window as character messages, for the place that
    /// holds the keyboard inside it. The real keyboard is not used and no
    /// window is brought forward, so only an app that acts on posted
    /// characters responds. Nothing reads the text back.
    fn post_text(
        &self,
        _window: &crate::WindowInfo,
        _text: &str,
        _lease: &InteractionLease,
    ) -> Result<OperationReport, AdapterError> {
        Err(AdapterError::not_supported("posted text"))
    }

    /// Milliseconds since the person last used the keyboard or mouse.
    fn user_idle_ms(&self) -> Result<u64, AdapterError> {
        Err(AdapterError::not_supported("user idle time"))
    }

    /// Whether keyboard and mouse input now goes to the lock screen or another secure desktop.
    fn input_locked(&self) -> Result<bool, AdapterError> {
        Err(AdapterError::not_supported("lock state"))
    }

    /// Whether `mouse_click_held` really keeps the button down.
    fn supports_held_click(&self) -> bool {
        false
    }

    /// Whether the person has pressed the stop key since this was last asked.
    fn stop_requested(&self) -> bool {
        false
    }

    fn cursor_position(&self) -> Result<crate::Point, AdapterError> {
        Err(AdapterError::not_supported("cursor position"))
    }

    /// Moves the real cursor along `path`. With `window`, stops unless that
    /// window stays in front and under the cursor.
    fn pointer_path(
        &self,
        _path: &[crate::PathSample],
        _window: Option<&str>,
        _lease: &InteractionLease,
    ) -> Result<(), AdapterError> {
        Err(AdapterError::not_supported("pointer path"))
    }

    fn mouse_click_held(
        &self,
        event: MouseEvent,
        _hold_ms: u64,
        lease: &InteractionLease,
    ) -> Result<OperationReport, AdapterError> {
        self.mouse_event(event, lease)
    }

    fn drag_along(
        &self,
        params: DragParams,
        _path: &[crate::PathSample],
        lease: &InteractionLease,
    ) -> Result<OperationReport, AdapterError> {
        self.drag(params, lease)
    }

    /// Puts the person's own pointer back and stops the helper that shows
    /// the agent pointer. Whether a running helper was asked to stop.
    fn restore_agent_pointer(&self) -> Result<bool, AdapterError> {
        Err(AdapterError::not_supported("agent pointer"))
    }

    /// Types text into whatever holds the keyboard in `process`. Core has
    /// already brought the window forward and confirmed it is the active
    /// one; the adapter verifies focus again and sends. Nothing reads the
    /// text back, so success is `delivered_unverified`.
    fn type_text_for_app(
        &self,
        _process: crate::ProcessIdentity,
        _text: &str,
        _policy: crate::InteractionPolicy,
        _lease: &InteractionLease,
    ) -> Result<crate::ActionResult, AdapterError> {
        Err(AdapterError::not_supported("typing into a window"))
    }

    /// Clicks the window-relative point of the window with `window_id`, without
    /// activating the window or moving the OS pointer. The adapter reads the live
    /// window bounds, refuses a point outside the window or owned by another
    /// process, and sends nothing in those cases. A click on a control that
    /// shows a menu or opens a dialog takes the user's foreground, so the
    /// adapter refuses it unsent with `POLICY_DENIED` unless `policy` allows it.
    fn mouse_click_for_window(
        &self,
        _window_id: &str,
        _event: MouseEvent,
        _policy: InteractionPolicy,
        _lease: &InteractionLease,
    ) -> Result<OperationReport, AdapterError> {
        Err(AdapterError::not_supported("mouse_click_for_window"))
    }

    fn key_event(
        &self,
        _combo: &KeyCombo,
        _down: bool,
        _lease: &InteractionLease,
    ) -> Result<(), AdapterError> {
        Err(AdapterError::not_supported("key_event"))
    }

    fn drag(
        &self,
        _params: DragParams,
        _lease: &InteractionLease,
    ) -> Result<OperationReport, AdapterError> {
        Err(AdapterError::not_supported("drag"))
    }

    fn drag_in_frames(
        &self,
        _params: DragParams,
        _frames: [&WindowFrame; 2],
        _lease: &InteractionLease,
    ) -> Result<OperationReport, AdapterError> {
        Err(AdapterError::not_supported("drag in window frames"))
    }

    /// Drops files onto a window at a point without the pointer or the
    /// keyboard, as a drag that starts outside every window. The window does
    /// not have to be in front. The report carries what the window answered.
    fn drop_files(
        &self,
        _drop: &crate::FileDrop,
        _lease: &InteractionLease,
    ) -> Result<OperationReport, AdapterError> {
        Err(AdapterError::not_supported("drop_files"))
    }

    fn clear_clipboard(&self, _lease: &InteractionLease) -> Result<OperationReport, AdapterError> {
        Err(AdapterError::not_supported("clear_clipboard"))
    }

    /// Reads the requested clipboard representation. Returns `Ok(None)`
    /// when the pasteboard has no data of the requested shape (or, for
    /// `Auto`, no data at all) — a normal, non-error outcome distinct from
    /// `Err(not_supported)`, which means this platform never implements
    /// clipboard reads.
    fn get_clipboard_content(
        &self,
        _format: ClipboardFormat,
        _deadline: Deadline,
    ) -> Result<Option<ClipboardContent>, AdapterError> {
        Err(AdapterError::not_supported("get_clipboard_content"))
    }

    fn set_clipboard_content(
        &self,
        _content: &ClipboardContent,
        _lease: &InteractionLease,
    ) -> Result<OperationReport, AdapterError> {
        Err(AdapterError::not_supported("set_clipboard_content"))
    }
}

#[cfg(test)]
#[path = "input_tests.rs"]
mod tests;
