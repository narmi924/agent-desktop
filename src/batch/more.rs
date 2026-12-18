//! Batch commands this build adds. They parse here, in the command table's
//! last arm, so the upstream table stays as it is.

use agent_desktop_core::AppError;
use serde_json::Value;

use super::{decode, no_args};
use crate::cli::Commands;

/// A command this build adds, or the upstream refusal of an unknown one.
pub(super) fn parse(command: &str, args: Value) -> Result<Commands, AppError> {
    match command {
        "ocr" => decode(command, args).map(Commands::Ocr),
        "page-option" => decode(command, args).map(Commands::PageOption),
        "drop-files" => decode(command, args).map(Commands::DropFiles),
        "restore-cursor" => no_args(command, args).map(|()| Commands::RestoreCursor),
        other => Err(AppError::invalid_input(format!(
            "Unknown batch command {}",
            crate::diagnostic::token_label(other)
        ))),
    }
}
