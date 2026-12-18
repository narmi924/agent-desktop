//! `type --interval-ms`: types text one keystroke unit at a time on a steady
//! clock, inside one command. The first unit is a full ref action: strict
//! resolution, actionability, cursor travel and verification, and a headed one
//! also focuses the target's window. The burst then keeps that element for the
//! remaining units and takes the interaction lease only while each unit is
//! delivered, so other callers act between keystrokes and per-keystroke
//! resolution cannot make the rhythm uneven. Each unit re-runs the live identity
//! check under that lease. Each unit still goes through the
//! adapter's own delivery checks, which for physical keystrokes confirm that the
//! target's process and focused element are unchanged before a key is posted.
//! The result is verified against the field as the last keystroke left it, and
//! a `--wait-for` condition is waited on once, after the last keystroke.

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::{
    AdapterError, AppError, DeliverySemantics,
    actions::action::Action,
    adapter::PlatformAdapter,
    commands::helpers::{RefArgs, execute_ref_action_landing},
    commands::type_text::{TypeArgs, default_timeout_ms},
    context::CommandContext,
};

mod clock;
mod human;
mod replace;

pub(crate) use crate::typing::keystroke_units;
use clock::Clock;
use human::PersonGuard;

pub(crate) fn execute(
    args: TypeArgs,
    interval_ms: u64,
    adapter: &dyn PlatformAdapter,
    context: &CommandContext,
    (tab, mode): (Option<&crate::RefEntry>, super::type_text::PageTypingMode),
) -> Result<Value, AppError> {
    let binding = tab.map(|tab| (tab, mode));
    crate::commands::helpers::validate_post_action_wait(context)?;
    let per_keystroke = context.clone().with_wait_selector(None);
    let started = Instant::now();
    let units = keystroke_units(&args.text);
    let steps = human::key_steps(&units, &args.ref_id, context)?;
    let mut clock = Clock {
        interval: Duration::from_millis(interval_ms),
        due: None,
    };
    let waits = args.timeout_ms != Some(0);
    let budget = |unit: &str| {
        args.timeout_ms
            .filter(|timeout_ms| *timeout_ms > 0)
            .unwrap_or_else(|| default_timeout_ms(unit))
    };
    let mut last = Value::Null;
    let mut person = PersonGuard::new(adapter, context);
    let replacing = binding.is_some_and(|(_, mode)| mode.replace);
    let partial = |error: AppError, typed: usize| {
        if replacing {
            replace::partial(error, typed, steps.len())
        } else {
            after_partial_delivery(error, typed, steps.len())
        }
    };
    let mut burst = if let Some((tab, mode)) = binding
        && mode.replace
    {
        Some(replace::start(&args, tab, adapter, &per_keystroke)?)
    } else {
        None
    };
    let mut landed_entry = None;
    for (index, step) in steps.iter().enumerate() {
        let unit = step.unit.as_str();
        let slot = clock.wait();
        person
            .before_key()
            .map_err(|error| partial(error.into(), index))?;
        let newline = mode.multiline && matches!(unit, "\r" | "\n" | "\r\n");
        if replacing
            && newline
            && let Some(burst) = &burst
        {
            replace::discard_tail(burst, adapter, context)
                .map_err(|e| replace::partial(e, index, steps.len()))?;
        }
        let action = if step.backspace || newline {
            Action::PressKey(crate::KeyCombo {
                key: if step.backspace {
                    "backspace"
                } else {
                    "return"
                }
                .into(),
                modifiers: Vec::new(),
            })
        } else {
            Action::TypeText(unit.to_owned())
        };
        let mut request = context
            .request_base(action)
            .with_typing_mode(crate::actions::TypingMode::FixedIntervalUnit);
        request.delivery.focused_page_typing =
            binding.is_some() || request.delivery.human.is_some();
        let mut landed = None;
        let delivered = match &burst {
            Some(burst) => deliver(adapter, burst, request, budget(unit)).map(|result| {
                if last.is_null() {
                    last = json!(result);
                }
                crate::ref_action::presentation::move_caret(
                    adapter,
                    context,
                    &burst.handle,
                    burst.entry.process.pid,
                );
            }),
            None => execute_ref_action_landing(
                RefArgs {
                    ref_id: args.ref_id.clone(),
                    timeout_ms: waits.then(|| budget(unit)),
                },
                adapter,
                request,
                &in_tab(&per_keystroke, binding.map(|(tab, _)| tab)),
            )
            .map(|(value, handle, entry)| {
                last = value;
                landed = Some((handle, entry));
            }),
        };
        delivered.map_err(|error| partial(error, index))?;
        person.key_sent();
        if replacing
            && newline
            && let Some(burst) = &burst
        {
            replace::start_line(burst, adapter, context)
                .map_err(|e| replace::partial(e, index + 1, steps.len()))?;
        }
        if let Some(delay) = steps.get(index + 1).and_then(|next| next.delay) {
            clock.interval = delay;
        }
        clock.delivered(slot);
        if let Some((handle, entry)) = landed {
            if index + 1 < steps.len() {
                burst = Some(
                    burst_around(handle, entry.clone(), adapter, binding.map(|(tab, _)| tab))
                        .map_err(|error| after_partial_delivery(error, index + 1, steps.len()))?,
                );
            }
            landed_entry = Some(entry);
        }
    }
    if let Some(burst) = &burst {
        let expected = if replacing {
            replace::discard_tail(burst, adapter, context)
                .map_err(|e| replace::partial(e, units.len(), units.len()))?;
            Some(args.text)
        } else {
            expected_final_value(&last, &units)
        };
        super::type_text_interval_verify::verify_burst(
            &mut last,
            adapter,
            &burst.handle,
            expected.as_deref(),
        );
    }
    let value = with_keystrokes(
        last,
        units.len(),
        human::pace_report(context, interval_ms, started),
    );
    if context.wait_selector().is_none() {
        return Ok(value);
    }
    let entry = burst.map(|burst| burst.entry).or(landed_entry);
    crate::commands::helpers::apply_post_action_wait(value, entry.as_ref(), adapter, context)
}

/// What the field should read once every keystroke has landed, when the first
/// keystroke's readback shows it was typed at the end of the field: that value
/// with the rest of the text after it. `None` when the field was not readable
/// or the text went in part way through it.
fn expected_final_value(first: &Value, units: &[String]) -> Option<String> {
    let after_first = first.pointer("/post_state/value")?.as_str()?;
    after_first
        .ends_with(units.first()?.as_str())
        .then(|| format!("{after_first}{}", units[1..].concat()))
}

/// The saved ref, its resolved element and process instance, which every later
/// keystroke must still reach.
struct Burst {
    entry: crate::RefEntry,
    handle: crate::NativeHandle,
    process: Option<crate::ProcessIdentity>,
    tab: Option<(crate::NativeHandle, String)>,
}

/// The context a keystroke dispatches under: scoped to the captured selected
/// tab when there is one, so dispatch confirms that tab is still in front.
fn in_tab(context: &CommandContext, tab: Option<&crate::RefEntry>) -> CommandContext {
    match tab {
        Some(tab) => context.clone().with_selected_tab(tab.clone(), None),
        None => context.clone(),
    }
}

fn burst_around(
    handle: crate::NativeHandle,
    entry: crate::RefEntry,
    adapter: &dyn PlatformAdapter,
    selected_tab: Option<&crate::RefEntry>,
) -> Result<Burst, AppError> {
    let process = entry
        .process
        .process_instance
        .as_deref()
        .filter(|instance| !instance.is_empty())
        .map(|instance| crate::ProcessIdentity::new(entry.process.pid, instance));
    let tab = selected_tab
        .map(|tab| -> Result<_, AppError> {
            let id = tab
                .identity
                .retained_object
                .as_ref()
                .filter(|s| s.starts_with("tab-instance:"))
                .ok_or_else(|| AdapterError::stale_ref_because("Cannot retain the selected tab"))?;
            let handle = adapter.resolve_locator_anchor(tab, None, crate::Deadline::standard()?)?;
            Ok((handle, id.clone()))
        })
        .transpose()?;
    Ok(Burst {
        entry,
        handle,
        process,
        tab,
    })
}

fn deliver(
    adapter: &dyn PlatformAdapter,
    burst: &Burst,
    request: crate::ActionRequest,
    timeout_ms: u64,
) -> Result<crate::ActionResult, AppError> {
    let deadline = crate::Deadline::after(timeout_ms)?;
    let lease = adapter.acquire_interaction_lease(deadline)?;
    confirm_target(adapter, burst, &request, deadline)?;
    if let Some((tab, id)) = &burst.tab {
        let live = adapter.get_live_element(tab, deadline)?;
        if live.identity.identifiers.retained_object() != Some(id.as_str())
            || !live.state.states.iter().any(|s| s == "selected")
        {
            return Err(
                AdapterError::stale_ref_because("The selected tab changed during typing")
                    .with_disposition(DeliverySemantics::not_delivered())
                    .into(),
            );
        }
    }
    let request = match &burst.process {
        Some(process) => request.with_expected_process(process.clone()),
        None => request,
    };
    Ok(adapter.execute_action(&burst.handle, request, &lease)?)
}

/// Re-runs the first keystroke's live check so a replacement element is refused.
fn confirm_target(
    adapter: &dyn PlatformAdapter,
    burst: &Burst,
    request: &crate::ActionRequest,
    deadline: crate::Deadline,
) -> Result<(), AppError> {
    crate::actionability::check_live_with_stability(
        &crate::actionability::LiveCheckTarget {
            entry: &burst.entry,
            handle: &burst.handle,
            adapter,
            deadline,
        },
        request,
        crate::actionability::StabilityExpectation::permissive(burst.entry.geometry.bounds_hash),
    )?;
    Ok(())
}

fn after_partial_delivery(error: AppError, typed: usize, total: usize) -> AppError {
    if typed == 0 {
        return error;
    }
    let adapter_error = match error {
        AppError::Adapter(error) => error,
        other => AdapterError::internal(other.to_string()),
    };
    let mut details = adapter_error.details.clone().unwrap_or_else(|| json!({}));
    if let Some(object) = details.as_object_mut() {
        object.insert("typed_keystrokes".into(), json!(typed));
        object.insert("keystrokes".into(), json!(total));
    }
    AppError::Adapter(
        adapter_error
            .with_details(details)
            .with_disposition(DeliverySemantics::delivered_unverified()),
    )
}

fn with_keystrokes(
    mut value: Value,
    keystrokes: usize,
    (key, pace): (&'static str, Value),
) -> Value {
    if let Some(object) = value.as_object_mut() {
        object.insert("keystrokes".into(), json!(keystrokes));
        object.insert(key.into(), pace);
    }
    value
}

#[cfg(test)]
#[path = "type_text_interval_tests.rs"]
mod tests;
