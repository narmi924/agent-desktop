use agent_desktop_core::AppError;

/// Parses an `x,y` point, refusing a shape that is not exactly two finite
/// numbers.
pub(crate) fn parse_xy(s: &str) -> Result<(f64, f64), AppError> {
    let (x_raw, y_raw) = s.split_once(',').ok_or_else(|| {
        AppError::invalid_input_with_suggestion(
            "Invalid coordinates. Expected format: x,y (e.g., 500,300)",
            "Pass both numbers as one word. In PowerShell, quote it when it comes from variables: --xy \"$x,$y\".",
        )
    })?;
    if y_raw.contains(',') {
        return Err(AppError::invalid_input(
            "Invalid coordinates. Expected exactly one comma",
        ));
    }
    let x: f64 = x_raw
        .trim()
        .parse()
        .map_err(|_| AppError::invalid_input("Invalid x coordinate"))?;
    let y: f64 = y_raw
        .trim()
        .parse()
        .map_err(|_| AppError::invalid_input("Invalid y coordinate"))?;
    if !x.is_finite() || !y.is_finite() {
        return Err(AppError::invalid_input(
            "Coordinates must be finite numbers",
        ));
    }
    Ok((x, y))
}

/// A posted click needs the captured image for the window it posts to, and
/// carries neither held keys nor a long press. Batch entries skip clap's own
/// argument rules, so they are checked here for both.
pub(crate) fn validate_posted_click(
    args: &crate::cli_args::actions::MouseClickArgs,
) -> Result<(), AppError> {
    if args.frame.is_none() {
        return Err(AppError::invalid_input(
            "--post needs --frame: the window to post to comes from the captured image",
        ));
    }
    if !args.modifiers.is_empty()
        || args.hold_ms.is_some()
        || !args.page_refs.is_empty()
        || args.window_id.is_some()
    {
        return Err(AppError::invalid_input(
            "--post cannot be combined with --modifiers, --hold-ms, --page-refs or --window-id",
        ));
    }
    Ok(())
}
