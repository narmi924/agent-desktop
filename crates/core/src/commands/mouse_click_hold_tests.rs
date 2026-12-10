//! `mouse-click --hold-ms`: a long press keeps the button down for its time.

use super::super::*;
use super::ModifierCaptureAdapter;
use crate::AdapterError;
use crate::adapter::{ActionOps, InputOps, ObservationOps, SystemOps};
use std::sync::Mutex;

struct HoldCapture(Mutex<Option<u64>>);

impl ObservationOps for HoldCapture {}
impl ActionOps for HoldCapture {}
impl SystemOps for HoldCapture {
    crate::adapter::guarded_interaction_lease!();
}

impl InputOps for HoldCapture {
    fn mouse_click_held(
        &self,
        _event: MouseEvent,
        hold_ms: u64,
        _lease: &crate::InteractionLease,
    ) -> Result<crate::OperationReport, AdapterError> {
        *self.0.lock().unwrap() = Some(hold_ms);
        Ok(crate::adapter::test_report())
    }

    fn supports_held_click(&self) -> bool {
        true
    }
}

fn long_press(hold_ms: u64, count: u32) -> MouseClickArgs {
    MouseClickArgs {
        x: 10.0,
        y: 20.0,
        button: MouseButton::Left,
        count,
        modifiers: Vec::new(),
        hold_ms: Some(hold_ms),
        window_id: None,
    }
}

#[test]
fn a_long_press_keeps_the_button_down_for_the_requested_time() {
    let adapter = HoldCapture(Mutex::new(None));
    execute(
        long_press(750, 1),
        &adapter,
        &CommandContext::default().with_headed(true),
    )
    .unwrap();
    assert_eq!(*adapter.0.lock().unwrap(), Some(750));
}

#[test]
fn a_long_press_outside_its_limits_is_refused() {
    let adapter = HoldCapture(Mutex::new(None));
    let context = CommandContext::default().with_headed(true);
    assert!(execute(long_press(0, 1), &adapter, &context).is_err());
    assert!(execute(long_press(10_001, 1), &adapter, &context).is_err());
    assert!(execute(long_press(500, 2), &adapter, &context).is_err());
    assert_eq!(*adapter.0.lock().unwrap(), None);
}

#[test]
fn a_platform_without_a_held_click_refuses_rather_than_pressing_briefly() {
    let adapter = ModifierCaptureAdapter::new();
    let error = execute(
        long_press(500, 1),
        &adapter,
        &CommandContext::default().with_headed(true),
    )
    .unwrap_err();
    assert!(error.to_string().contains("hold-ms"));
    assert!(adapter.captured.lock().unwrap().is_none());
}
