use std::path::PathBuf;

/// Conditions wrapped around a mutating command.
#[derive(Debug, Clone, Default)]
pub struct ActionGuards {
    pub expect_file: Option<PathBuf>,
    pub expect_within_ms: u64,
    pub when_idle_ms: Option<u64>,
}

/// How a command's input is delivered, as the command line asks: in the
/// foreground or not, at a person's pace or not, and with which guards.
#[derive(Debug, Clone, Default)]
pub struct InputStyle {
    pub headed: bool,
    pub human: Option<crate::HumanInput>,
    pub guards: ActionGuards,
}
