//! `SetFocus` with focused-element verification.
//!
//! UIA `SetFocus` moves the desktop foreground window (A3-4, A19-5), so it is
//! a headed rung and headless dispatch is refused with `POLICY_DENIED`.
//! Headed dispatch verifies by comparing the automation client's focused
//! element to the target.

use agent_desktop_core::{
    Action, ActionResult, AdapterError, Deadline, ProcessIdentity,
    actions::action_request::ActionRequest,
};

#[cfg(target_os = "windows")]
mod imp {
    use super::{Action, ActionRequest, ActionResult, AdapterError, Deadline, ProcessIdentity};
    use crate::actions::chain::{offered, rung};
    use crate::actions::mutation::{classify_mutation, classify_success};
    use crate::tree::automation::{automation_client, failure_of};
    use crate::tree::element::UIAElement;
    use crate::tree::properties::property_ids::TreeProperty;
    use crate::tree::properties::read_one;
    use crate::tree::walk::walker_source::same_element;
    use agent_desktop_core::DeliveryOutcome;

    const SET_FOCUS_API: &str = "UIElement.SetFocus";
    const SET_FOCUS_OP: &str = "SetFocus";
    const FOCUS_CLIMB_LIMIT: usize = 24;
    const FOCUS_SUGGESTION: &str = "SetFocus is not available on this element.";

    pub(crate) fn focus_element(
        element: &UIAElement,
        request: &ActionRequest,
        deadline: Deadline,
    ) -> Result<ActionResult, AdapterError> {
        let mut set_focus = || {
            let delivered = invoke_focus(element)?;
            Ok(DeliveryOutcome::from_delivery(
                delivered,
                delivered && focus_matches_target(element)?,
            ))
        };
        let steps = agent_desktop_core::execute_chain(
            &mut offered([rung(SET_FOCUS_API, true, true, &mut set_focus)]),
            request.policy,
            deadline,
            FOCUS_SUGGESTION,
        )?;
        Ok(ActionResult::from_execution(&Action::SetFocus, steps))
    }

    fn invoke_focus(element: &UIAElement) -> Result<bool, AdapterError> {
        match element.0.set_focus() {
            Ok(()) => classify_success(),
            Err(error) => classify_mutation(SET_FOCUS_OP, SET_FOCUS_API, &failure_of(&error)),
        }
    }

    fn focus_matches_target(element: &UIAElement) -> Result<bool, AdapterError> {
        let client = automation_client()?;
        match client.get_focused_element() {
            Ok(focused) => Ok(same_element(&client, element, &UIAElement::from(focused))),
            Err(_) => Ok(false),
        }
    }

    /// Whether the element is the keyboard target and the operating system
    /// confirms its own window holds the focus. The provider's focus flag is
    /// only a hint; a target-supplied flag alone never licenses typing.
    pub(crate) fn keyboard_focus_ready(
        element: &UIAElement,
        target: &ProcessIdentity,
        deadline: Deadline,
        allow_owned_list: bool,
    ) -> Result<bool, AdapterError> {
        let focused = focus_ready_from(
            focus_matches_target(element)?,
            || focus_is_inside_target(element, deadline),
            || has_active_caret(element),
        )?;
        if !(focused || (allow_owned_list && controls_focused_list(element, deadline)?)) {
            return Ok(false);
        }
        Ok(crate::actions::keyboard_owner::is_verified(
            element, target, deadline,
        ))
    }

    pub(crate) fn focus_ready_from(
        exact: bool,
        inside: impl FnOnce() -> Result<bool, AdapterError>,
        caret: impl FnOnce() -> bool,
    ) -> Result<bool, AdapterError> {
        Ok(exact || inside()? || caret())
    }

    /// A composite control such as an editable combo box reports keyboard focus
    /// while the focused element is its inner edit. The flag alone can outlive
    /// real focus, so the focused element must also sit under the target.
    fn focus_is_inside_target(
        element: &UIAElement,
        deadline: Deadline,
    ) -> Result<bool, AdapterError> {
        if read_one(element, TreeProperty::HasKeyboardFocus).flag() != Some(true) {
            return Ok(false);
        }
        let client = automation_client()?;
        let (Ok(mut node), Ok(walker)) =
            (client.get_focused_element(), client.get_raw_view_walker())
        else {
            return Ok(false);
        };
        for _ in 0..FOCUS_CLIMB_LIMIT {
            deadline.ensure_remaining()?;
            let Ok(parent) = walker.get_parent(&node) else {
                return Ok(false);
            };
            if client
                .compare_elements(&parent, &element.0)
                .unwrap_or(false)
            {
                return Ok(true);
            }
            node = parent;
        }
        Ok(false)
    }

    fn has_active_caret(element: &UIAElement) -> bool {
        element
            .0
            .get_pattern::<uiautomation::patterns::UITextPattern>()
            .ok()
            .and_then(|pattern| pattern.get_caret_range().ok())
            .is_some_and(|(active, _)| active)
    }

    pub(crate) fn controls_focused_list(
        element: &UIAElement,
        deadline: Deadline,
    ) -> Result<bool, AdapterError> {
        deadline.ensure_remaining()?;
        let controls = element.0.get_controller_for().unwrap_or_default();
        let client = automation_client()?;
        let (Ok(mut focused), Ok(walker)) =
            (client.get_focused_element(), client.get_raw_view_walker())
        else {
            return Ok(false);
        };
        use uiautomation::types::{ControlType, UIProperty};
        if focused.get_control_type().ok() == Some(ControlType::Edit) {
            return Ok(false);
        }
        let mut inside_list = false;
        for _ in 0..24 {
            deadline.ensure_remaining()?;
            inside_list |= focused.get_control_type().ok() == Some(ControlType::List);
            if inside_list {
                if controls
                    .iter()
                    .any(|c| client.compare_elements(c, &focused).unwrap_or(false))
                {
                    return Ok(true);
                }
                let aria_role =
                    read_one(&UIAElement::from(focused.clone()), TreeProperty::AriaRole)
                        .non_blank_text();
                if aria_role.is_some_and(|role| role.split_whitespace().any(|role| role == "code"))
                {
                    let condition = client.create_property_condition(
                        UIProperty::ControlType,
                        uiautomation::variants::Variant::from(ControlType::Edit as i32),
                        None,
                    );
                    let editors = condition.and_then(|condition| {
                        focused.find_all(uiautomation::types::TreeScope::Descendants, &condition)
                    });
                    return Ok(editors.is_ok_and(|editors| matches!(editors.as_slice(),[editor] if client.compare_elements(editor,&element.0).unwrap_or(false))));
                }
            }
            let Ok(parent) = walker.get_parent(&focused) else {
                break;
            };
            focused = parent;
        }
        Ok(false)
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use super::{ActionRequest, ActionResult, AdapterError, Deadline};
    use crate::tree::element::UIAElement;

    pub(crate) fn focus_element(
        _element: &UIAElement,
        _request: &ActionRequest,
        _deadline: Deadline,
    ) -> Result<ActionResult, AdapterError> {
        Err(AdapterError::not_supported("SetFocus"))
    }
}

pub(crate) use imp::focus_element;

#[cfg(target_os = "windows")]
pub(crate) use imp::keyboard_focus_ready;

#[cfg(all(test, target_os = "windows"))]
pub(crate) use imp::focus_ready_from;

#[cfg(all(test, target_os = "windows"))]
#[path = "focus_tests.rs"]
mod tests;
