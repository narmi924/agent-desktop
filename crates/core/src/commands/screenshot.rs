use crate::{
    AdapterError, AppError, ErrorCode,
    adapter::{PlatformAdapter, ScreenshotTarget},
};
use base64::Engine;
use serde_json::{Value, json};
use std::path::PathBuf;

pub struct ScreenshotArgs {
    pub app: Option<String>,
    pub window_id: Option<String>,
    pub screen: Option<usize>,
    pub output_path: Option<PathBuf>,
}

pub fn execute(args: ScreenshotArgs, adapter: &dyn PlatformAdapter) -> Result<Value, AppError> {
    execute_region(args, None, adapter)
}

pub fn execute_region(
    args: ScreenshotArgs,
    region: Option<&str>,
    adapter: &dyn PlatformAdapter,
) -> Result<Value, AppError> {
    let region = region.map(|s| -> Result<[u32;4],AppError> {
        let invalid = || AppError::invalid_input("Region must be x,y,width,height in nonnegative image pixels, with positive dimensions");
        let parts: Vec<u32> = s.split(',').map(|v|v.parse().map_err(|_|invalid())).collect::<Result<_,_>>()?;
        let r: [u32;4] = parts.try_into().map_err(|_|invalid())?;
        if r[2]==0 || r[3]==0 {return Err(invalid());}
        Ok(r)
    }).transpose()?;
    let deadline = crate::Deadline::standard()?;
    let target = resolve_target(&args, adapter, deadline)?;
    let mut buf = adapter.screenshot(target, deadline)?;
    let full = [buf.width, buf.height];
    if let Some([x, y, w, h]) = region {
        if x.checked_add(w).is_none_or(|v| v > full[0])
            || y.checked_add(h).is_none_or(|v| v > full[1])
        {
            return Err(AppError::invalid_input(
                "Region is outside the captured image",
            ));
        }
        buf = adapter.crop_screenshot(buf, [x, y, w, h], deadline)?;
    }
    let mut reply = json!({"format":buf.format.as_str(),"width":buf.width,"height":buf.height,"scale_factor":buf.scale_factor});
    if region.is_some() {
        reply["full_size"] = json!(full);
    }
    if let Some(path) = args.output_path {
        crate::refs::write_user_file(&path, &buf.data)
            .map_err(|error| crate::refs::unwritable_output("the screenshot", &path, error))?;
        reply["path"] = json!(path.to_string_lossy());
    } else {
        let encoded = base64::engine::general_purpose::STANDARD.encode(&buf.data);
        reply["data"] = json!(encoded);
    }
    Ok(reply)
}

pub(crate) fn capture_image(
    args: &ScreenshotArgs,
    adapter: &dyn PlatformAdapter,
    deadline: crate::Deadline,
) -> Result<crate::ImageBuffer, AppError> {
    let target = resolve_target(args, adapter, deadline)?;
    Ok(adapter.screenshot(target, deadline)?)
}

fn resolve_target(
    args: &ScreenshotArgs,
    adapter: &dyn PlatformAdapter,
    deadline: crate::Deadline,
) -> Result<ScreenshotTarget, AppError> {
    if args.screen.is_some() && (args.app.is_some() || args.window_id.is_some()) {
        return Err(AppError::invalid_input_with_suggestion(
            "--screen cannot be combined with --app or --window-id",
            "Choose exactly one display target or one app/window target.",
        ));
    }
    if let Some(screen) = args.screen {
        let displays = adapter.list_displays(deadline).map_err(AppError::from)?;
        if screen >= displays.len() {
            return Err(AppError::Adapter(
                AdapterError::new(
                    ErrorCode::InvalidArgs,
                    format!(
                        "Display index {screen} out of range; {} display(s) available",
                        displays.len()
                    ),
                )
                .with_suggestion(
                    "Run 'list-displays' to see the display indexes this session has, then use one of them",
                )
                .with_details(json!({
                    "display_count": displays.len(),
                    "display_ids": displays.iter().map(|display| display.id.clone()).collect::<Vec<_>>()
                }))
                .with_disposition(crate::DeliverySemantics::not_delivered()),
            ));
        }
        return Ok(ScreenshotTarget::Display {
            index: screen,
            expected: displays[screen].clone(),
        });
    }

    if args.window_id.is_some() || args.app.is_some() {
        let window = crate::system::scoped_window::resolve_scoped_window(
            args.window_id.as_deref(),
            args.app.as_deref(),
            adapter,
            deadline,
        )?;
        require_process_identity(&window)?;
        return Ok(ScreenshotTarget::ExactWindow(window));
    }

    Ok(ScreenshotTarget::FullScreen)
}

fn require_process_identity(window: &crate::WindowInfo) -> Result<(), AppError> {
    if window
        .process_instance
        .as_deref()
        .is_some_and(|instance| !instance.is_empty())
    {
        return Ok(());
    }
    Err(AppError::Adapter(
        AdapterError::new(
            ErrorCode::ActionNotSupported,
            "Matching window has incomplete process identity",
        )
        .with_suggestion("Refresh the target with 'list-windows', then retry")
        .with_disposition(crate::DeliverySemantics::not_delivered()),
    ))
}
