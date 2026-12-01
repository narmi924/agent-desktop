use crate::ref_action::ref_action_context::RefActionContext;
use crate::refs::resolve_saved_ref::{observe_whole_window, recorded_window};
use crate::{AdapterError, RefEntry};

fn refused(message: &str) -> AdapterError {
    AdapterError::stale_ref_because(message).with_suggestion(
        "Capture the intended control and its selected tab together before acting.",
    )
}

/// Confirms, right before dispatch, that the tab the command was scoped to is
/// still the selected one, and for a page choice that its document is the one
/// captured. A command scoped to no tab passes.
pub(crate) fn check(target: &RefActionContext<'_>) -> Result<(), AdapterError> {
    let Some((tab, document)) = target.context.selected_tab() else {
        return Ok(());
    };
    let tree = observe(tab, target)?;
    if let Some(doc) = document {
        if doc.process != tab.process
            || doc.source.source_window_id != tab.source.source_window_id
            || !tree.is_exhaustive()
        {
            return Err(refused(
                "Cannot establish the complete form in the selected tab",
            ));
        }
        crate::ref_action::page::capture::confirm_document(
            &tree.into_accessibility_tree()?,
            doc,
            target.entry,
        )?;
    }
    Ok(())
}

/// Matches the tab by its native instance alone: a browser history restore can
/// change its title or description while the same instance stays selected.
pub(crate) fn observe(
    tab: &RefEntry,
    target: &RefActionContext<'_>,
) -> Result<crate::locator::live_locator::ObservedTree, AdapterError> {
    let captured = tab
        .identity
        .retained_object
        .as_deref()
        .filter(|token| token.starts_with("tab-instance:"))
        .ok_or_else(|| refused("The capture lacks a document tab instance"))?;
    if tab.identity.role != "tab"
        || !tab.capabilities.states.iter().any(|s| s == "selected")
        || tab.source.source_window_id.is_none()
        || tab.source.source_window_id != target.entry.source.source_window_id
        || tab.process.identity().is_none()
        || tab.process.identity() != target.entry.process.identity()
    {
        return Err(refused(
            "The captured tab was not selected in the control's window",
        ));
    }
    let window = recorded_window(target.adapter, tab, target.deadline)?;
    if window.process_instance != tab.process.process_instance {
        return Err(refused("The captured tab's process changed"));
    }
    let options = crate::adapter::TreeOptions {
        surface: tab.source.source_surface,
        force_renderer_accessibility: tab.source.renderer_accessibility_forced,
        ..Default::default()
    };
    let tree = observe_whole_window(target.adapter, &options, &window, target.deadline)?;
    if !tree.is_exhaustive() {
        return Err(refused("Cannot establish all tabs in the captured window"));
    }
    let mut matches = tree
        .nodes
        .iter()
        .map(|n| &n.evidence)
        .filter(|n| n.identifiers.retained_object() == Some(captured));
    let Some(live) = matches.next() else {
        return Err(refused("The captured tab is no longer in the window"));
    };
    let selected = live
        .states
        .known()
        .is_some_and(|s| s.iter().any(|v| v == "selected"));
    if matches.next().is_some() || live.role.known().map(String::as_str) != Some("tab") || !selected
    {
        return Err(refused(
            "The captured document tab changed or is no longer selected",
        ));
    }
    target
        .adapter
        .validate_saved_ref_context(tab, Some(captured))?;
    Ok(tree)
}

/// Whether the command acts on a page choice, which resolves only through the
/// native instance it was captured as.
pub(crate) fn is_choice(target: &RefActionContext<'_>) -> bool {
    matches!(target.context.selected_tab(), Some((_, Some(_))))
}

/// The element to act on after a scroll: a page choice is resolved again
/// through its native instance, since the scroll's own re-resolution does not
/// require it; any other control keeps the element the scroll returned, or
/// `fallback` when it returned none.
pub(crate) fn after_scroll(
    target: &RefActionContext<'_>,
    recovered: Option<crate::NativeHandle>,
    fallback: impl FnOnce() -> Result<crate::NativeHandle, AdapterError>,
) -> Result<crate::NativeHandle, AdapterError> {
    match recovered {
        Some(handle) if !is_choice(target) => Ok(handle),
        _ => resolve_or(target, fallback),
    }
}

/// A page choice's element, after confirming its tab and document, or
/// `fallback` for any other control.
fn resolve_or(
    target: &RefActionContext<'_>,
    fallback: impl FnOnce() -> Result<crate::NativeHandle, AdapterError>,
) -> Result<crate::NativeHandle, AdapterError> {
    if is_choice(target) {
        choice(target)
    } else {
        fallback()
    }
}

/// A page choice's element, once its tab and document are confirmed.
pub(crate) fn choice(target: &RefActionContext<'_>) -> Result<crate::NativeHandle, AdapterError> {
    check(target)?;
    resolve_choice(target)
}

pub(crate) fn resolve_choice(
    target: &RefActionContext<'_>,
) -> Result<crate::NativeHandle, AdapterError> {
    let mut anchor = target.entry.clone();
    let id = anchor
        .identity
        .retained_object
        .as_deref()
        .filter(|s| s.starts_with("choice-instance:"))
        .ok_or_else(|| refused("This control has no captured native instance"))?;
    anchor.identity.retained_object = Some(format!("require:{id}"));
    target
        .adapter
        .resolve_locator_anchor(&anchor, None, target.deadline)
}
