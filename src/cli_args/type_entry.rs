//! How `type` enters its text: where the caret goes first, and whether a
//! line break is the Enter key or the field is replaced.

use agent_desktop_core::AppError;
use serde::Deserialize;

#[derive(Clone, Copy, Debug, clap::ValueEnum, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum CaretPlaceArg {
    Start,
    End,
}

#[derive(Clone, Copy, Debug, clap::ValueEnum, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum PageEntryMode {
    Multiline,
    Replace,
    ReplaceMultiline,
}

/// Posted text goes to the window `--window-id` names, at once, as given: it
/// has no ref, no pace, no tab and no caret placement. Batch entries skip
/// clap's own argument rules, so they are checked here.
pub(crate) fn validate_posted_text(
    args: &crate::cli_args::actions::TypeArgs,
) -> Result<(), AppError> {
    if args.window_id.is_none() {
        return Err(AppError::invalid_input(
            "--post needs --window-id: the text goes to that window",
        ));
    }
    if args.interval_ms.is_some()
        || args.selected_tab.is_some()
        || args.entry_mode.is_some()
        || args.at.is_some()
    {
        return Err(AppError::invalid_input(
            "--post cannot be combined with --interval-ms, --selected-tab, --entry-mode or --at",
        ));
    }
    Ok(())
}
