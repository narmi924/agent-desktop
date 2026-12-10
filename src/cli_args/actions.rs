use agent_desktop_core::AppError;
use clap::Parser;
use serde::Deserialize;

pub(crate) use super::page_choice::{ChoiceOperation, ClickArgs, PageOptionArgs};
use super::point::parse_xy;
use super::type_entry::{CaretPlaceArg, PageEntryMode};

fn default_scroll_amount() -> u32 {
    3
}

fn default_mouse_button() -> String {
    "left".to_string()
}

fn default_mouse_click_count() -> u32 {
    1
}

fn default_scroll_direction() -> String {
    "down".to_string()
}

fn default_ref_timeout_ms() -> u64 {
    5000
}

#[derive(Parser, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TypeArgs {
    #[arg(
        value_name = "REF",
        required_unless_present = "window_id",
        help = "Qualified ref from snapshot (@<snapshot_id>:eN); with --window-id, the text to type"
    )]
    #[serde(default)]
    pub ref_id: Option<String>,
    #[arg(
        value_name = "TEXT",
        allow_hyphen_values = true,
        help = "Text to type",
        required_unless_present_any = ["stdin", "window_id"],
        conflicts_with = "stdin"
    )]
    pub text: Option<String>,
    #[arg(
        long = "window-id",
        value_name = "ID",
        conflicts_with = "selected_tab",
        help = "Type into the place that has keyboard focus in this window, for windows that expose no field ref; needs --headed and reports delivered_unverified. --interval-ms and --human pace it one keystroke at a time"
    )]
    #[serde(default)]
    pub window_id: Option<String>,
    #[arg(
        long = "timeout-ms",
        help = "Maximum wait in milliseconds, covering ref resolution, actionability and delivery of the text; default 5000 plus 30 per character of TEXT; 0 disables the wait"
    )]
    #[serde(default)]
    pub timeout_ms: Option<u64>,
    #[arg(
        long,
        help = "Read up to 10,000 bytes of UTF-8 text from a pipe or file"
    )]
    #[serde(skip)]
    pub stdin: bool,
    #[arg(
        long = "interval-ms",
        value_parser = clap::value_parser!(u64).range(1..=2000),
        help = "Type one keystroke every N ms (1-2000) instead of inserting TEXT at once; --timeout-ms then applies to each keystroke, and 0 makes each keystroke try once"
    )]
    #[serde(default)]
    pub interval_ms: Option<u64>,
    /// Type into this captured tab while its editor has keyboard focus
    #[arg(long, requires = "interval_ms")]
    #[serde(default)]
    pub selected_tab: Option<String>,
    /// multiline presses Enter for each line break, where Enter starts a new line; the replace modes need --selected-tab
    #[arg(long, value_enum)]
    #[serde(default)]
    pub entry_mode: Option<PageEntryMode>,
    /// Put the caret at the start or the end of the field before typing; needs --headed
    #[arg(long, value_enum, value_name = "PLACE")]
    #[serde(default)]
    pub at: Option<CaretPlaceArg>,
    /// Windows: with --window-id, send the text to that window as character messages; the window stays where it is and the keyboard stays with the person, so --headed is not needed. Only apps that take posted characters respond (not Chromium or Electron); line breaks are refused
    #[arg(
        long,
        requires = "window_id",
        conflicts_with_all = ["interval_ms", "selected_tab", "entry_mode", "at"]
    )]
    #[serde(default)]
    pub post: bool,
}

impl TypeArgs {
    pub(crate) fn effective_timeout_ms(&self) -> u64 {
        if let Some(interval_ms) = self.interval_ms {
            return agent_desktop_core::commands::type_text::interval_budget_ms(
                self.text.as_deref().unwrap_or_default(),
                interval_ms,
                self.timeout_ms,
            );
        }
        self.timeout_ms.unwrap_or_else(|| {
            agent_desktop_core::commands::type_text::default_timeout_ms(
                self.text.as_deref().unwrap_or_default(),
            )
        })
    }
}

#[derive(Parser, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SetValueArgs {
    #[arg(
        value_name = "REF",
        help = "Qualified ref from snapshot (@<snapshot_id>:eN)"
    )]
    pub ref_id: String,
    #[arg(
        value_name = "VALUE",
        allow_hyphen_values = true,
        help = "Value to set",
        required_unless_present = "stdin",
        conflicts_with = "stdin"
    )]
    pub value: Option<String>,
    #[arg(
        long = "timeout-ms",
        default_value_t = 5000,
        help = "Maximum ref-resolution and transient-actionability wait in milliseconds; terminal failures return immediately"
    )]
    #[serde(default = "default_ref_timeout_ms")]
    pub timeout_ms: u64,
    #[arg(long, help = "Read up to 128 KiB of UTF-8 text from a pipe or file")]
    #[serde(skip)]
    pub stdin: bool,
    #[serde(default)]
    #[arg(
        long,
        value_name = "REF",
        help = "Require this same-snapshot document tab to still be selected (Windows)"
    )]
    pub selected_tab: Option<String>,
}

#[derive(Parser, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SelectArgs {
    #[arg(
        value_name = "REF",
        help = "Qualified ref from snapshot (@<snapshot_id>:eN)"
    )]
    pub ref_id: String,
    #[arg(value_name = "VALUE", help = "Option to select")]
    pub value: String,
    #[arg(
        long = "timeout-ms",
        default_value_t = 5000,
        help = "Maximum ref-resolution and transient-actionability wait in milliseconds; terminal failures return immediately"
    )]
    #[serde(default = "default_ref_timeout_ms")]
    pub timeout_ms: u64,
}

#[derive(Parser, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ScrollArgs {
    #[arg(
        value_name = "REF",
        help = "Qualified ref from snapshot (@<snapshot_id>:eN)"
    )]
    pub ref_id: String,
    #[arg(
        long,
        default_value = "down",
        help = "Direction: up, down, left, right"
    )]
    #[serde(default = "default_scroll_direction")]
    pub direction: String,
    #[arg(long, default_value = "3", help = "Number of scroll units")]
    #[serde(default = "default_scroll_amount")]
    pub amount: u32,
    #[arg(
        long = "timeout-ms",
        default_value_t = 5000,
        help = "Maximum ref-resolution and transient-actionability wait in milliseconds; terminal failures return immediately"
    )]
    #[serde(default = "default_ref_timeout_ms")]
    pub timeout_ms: u64,
}

#[derive(Parser, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PressArgs {
    #[arg(
        value_name = "COMBO",
        help = "Key combo: return, escape, cmd+c, shift+tab ...; a side modifier is l or r plus a neutral name, such as lcmd rcmd lwin rwin lsuper rsuper lalt ralt lopt ropt lctrl rctrl lshift rshift, and the key may be one (lcmd+rcmd)"
    )]
    pub combo: String,
    #[arg(
        long,
        help = "Target application name; keys go to its process without focusing it (--headed focuses its window first)"
    )]
    pub app: Option<String>,
    #[arg(
        long = "window-id",
        help = "Target the application instance that owns this window (from list-windows); \
                use it when several instances share one name"
    )]
    #[serde(default)]
    pub window_id: Option<String>,
    #[arg(
        long,
        help = "Send the combo even if the adapter flags it as a dangerous shortcut"
    )]
    #[serde(default)]
    pub force: bool,
}

#[derive(Parser, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct KeyComboArgs {
    #[arg(
        value_name = "COMBO",
        help = "Key or modifier to hold/release: shift, meta, ctrl ... (cmd is accepted); the command is rejected in stateless mode, use press instead"
    )]
    pub combo: String,
    #[arg(
        long,
        help = "Send the combo even if the adapter flags it as a dangerous shortcut"
    )]
    #[serde(default)]
    pub force: bool,
}

#[derive(Parser, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct HoverArgs {
    #[arg(
        value_name = "REF",
        help = "Element ref to hover over; requires --headed"
    )]
    pub ref_id: Option<String>,
    #[arg(
        long,
        help = "Absolute coordinates as x,y; requires --headed; write a negative value with = (--xy=-100,50)"
    )]
    pub xy: Option<String>,
    #[arg(
        long,
        help = "Reserved for compatibility; positive values are rejected in stateless mode (run hover, then `wait <ms>` instead)"
    )]
    pub duration: Option<u64>,
    #[arg(
        long = "timeout-ms",
        default_value_t = 5000,
        help = "Maximum ref-resolution and transient-actionability wait in milliseconds; terminal failures return immediately"
    )]
    #[serde(default = "default_ref_timeout_ms")]
    pub timeout_ms: u64,
}

#[derive(Parser, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MouseMoveArgs {
    #[arg(
        long,
        help = "Absolute coordinates as x,y; requires --headed; write a negative value with = (--xy=-100,50)"
    )]
    pub xy: String,
    /// Captured tab and document refs, optionally followed by the required pointer receiver
    #[arg(long, num_args = 1..=3, value_name = "REF")]
    #[serde(default)]
    pub page_refs: Vec<String>,
    /// Captured window image from the companion's view command; --xy is then in that image's pixels
    #[arg(long, value_name = "IMAGE.png", conflicts_with = "page_refs")]
    #[serde(default)]
    pub frame: Option<std::path::PathBuf>,
}

#[derive(Parser, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MouseClickArgs {
    #[arg(
        long,
        required_unless_present = "window_id",
        conflicts_with_all = ["window_id", "window_xy"],
        help = "Absolute coordinates as x,y; requires --headed; write a negative value with = (--xy=-100,50)"
    )]
    #[serde(default)]
    pub xy: Option<String>,
    #[arg(
        long,
        requires = "window_xy",
        conflicts_with_all = ["page_refs", "frame", "hold_ms", "post"],
        help = "Window id from list-windows; clicks without raising the window or moving the pointer"
    )]
    #[serde(default)]
    pub window_id: Option<String>,
    #[arg(
        long,
        requires = "window_id",
        help = "Point relative to the window's top-left corner as x,y; used with --window-id"
    )]
    #[serde(default)]
    pub window_xy: Option<String>,
    #[arg(
        long,
        default_value = "left",
        help = "Mouse button: left, right, middle"
    )]
    #[serde(default = "default_mouse_button")]
    pub button: String,
    #[arg(long, default_value = "1", help = "Number of clicks")]
    #[serde(default = "default_mouse_click_count")]
    pub count: u32,
    #[arg(
        long,
        value_name = "MODIFIER",
        help = "Held modifiers: shift, meta, ctrl, alt (repeatable; cmd is accepted)"
    )]
    #[serde(default)]
    pub modifiers: Vec<String>,
    /// Captured tab and document refs, optionally followed by the required pointer receiver
    #[arg(long, num_args = 1..=3, value_name = "REF")]
    #[serde(default)]
    pub page_refs: Vec<String>,
    /// Captured window image from the companion's view command; --xy is then in that image's pixels
    #[arg(long, value_name = "IMAGE.png", conflicts_with = "page_refs")]
    #[serde(default)]
    pub frame: Option<std::path::PathBuf>,
    /// Windows: keep the button down this long, for a long press (1 to 10000; one click)
    #[arg(long, value_name = "MS", conflicts_with_all = ["page_refs", "frame"])]
    #[serde(default)]
    pub hold_ms: Option<u64>,
    /// Windows: post the click to the window under the point as window messages; the cursor and the window in front stay as they are, so --headed is not needed. Needs --frame
    #[arg(long, requires = "frame", conflicts_with = "modifiers")]
    #[serde(default)]
    pub post: bool,
}

impl MouseClickArgs {
    /// The click point and the window it belongs to: absolute `--xy`, or
    /// `--window-id` with its window-relative `--window-xy`.
    pub(crate) fn resolved_point(&self) -> Result<(f64, f64, Option<String>), AppError> {
        match (&self.xy, &self.window_id, &self.window_xy) {
            (Some(xy), None, None) => {
                let (x, y) = parse_xy(xy)?;
                Ok((x, y, None))
            }
            (None, Some(window_id), Some(window_xy)) => {
                let (x, y) = parse_xy(window_xy)?;
                Ok((x, y, Some(window_id.clone())))
            }
            _ => Err(AppError::invalid_input(
                "mouse-click needs --xy, or --window-id with --window-xy, not a mix",
            )),
        }
    }
}

#[derive(Parser, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MousePointArgs {
    #[arg(
        long,
        help = "Absolute coordinates as x,y; requires --headed; write a negative value with = (--xy=-100,50)"
    )]
    pub xy: String,
    #[arg(
        long,
        default_value = "left",
        help = "Mouse button: left, right, middle"
    )]
    #[serde(default = "default_mouse_button")]
    pub button: String,
    #[arg(
        long,
        value_name = "MODIFIER",
        help = "Held modifiers: shift, meta, ctrl, alt (repeatable; cmd is accepted)"
    )]
    #[serde(default)]
    pub modifiers: Vec<String>,
}

#[cfg(test)]
#[path = "actions_tests.rs"]
mod tests;
