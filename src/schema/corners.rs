//! `[hot_corners]` of `metator.toml`: the pointer resting in a corner of a
//! monitor runs an action.
//!
//! ```toml
//! [hot_corners]
//! enabled = true      # every corner on or off
//! size = 3            # the corner's square, in logical pixels
//! delay = 200         # how long the pointer rests there first, in ms
//!
//! [[hot_corners.corner]]
//! corner = "top-left"
//! action = "toggle-overview"
//!
//! [[hot_corners.corner]]
//! corner = "bottom-right"
//! on_output = "DP-1"
//! action = "spawn"
//! command = ["victi-shell", "msg", "launcher", "toggle"]
//! delay = 400
//! ```
//!
//! An entry's `action` and its arguments (`command`, `workspace`, `output`,
//! ...) are those of a `[[bindings]]` entry, read by the same parser. No
//! corner is configured by default. How metator decides (once per entry
//! into the corner, never with a button held, over a fullscreen window, at
//! the lock screen, or at a corner two monitors share unless `inner`) is in
//! metator's `docs/architecture.md`, "Hot corners".

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

use super::metator::{
    Action, ActionName, KeyboardLayout, Mode, RawAction, SizeChange, WorkspaceRef, action_of, raw_action,
};
use super::shell::Corner;
use crate::LayoutKind;

/// The default of `size`.
pub const DEFAULT_SIZE: u32 = 3;
/// The default of `delay`, in milliseconds.
pub const DEFAULT_DELAY: u32 = 200;
/// The largest `size`.
pub const MAX_SIZE: u32 = 64;
/// The longest `delay`, in milliseconds.
pub const MAX_DELAY: u32 = 5000;

/// The `[hot_corners]` table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HotCornersConfig {
    /// Every corner on (the default) or off, without losing the list.
    pub enabled: bool,
    /// The side of a corner's square, in logical pixels (1 to 64).
    #[serde(deserialize_with = "size")]
    pub size: u32,
    /// How long the pointer must rest in a corner before its action runs,
    /// in milliseconds (0 to 5000), for the corners that do not say.
    #[serde(deserialize_with = "delay")]
    pub delay: u32,
    /// The corners, in the order written. None by default.
    #[serde(rename = "corner", skip_serializing_if = "Vec::is_empty")]
    pub corners: Vec<HotCorner>,
}

impl Default for HotCornersConfig {
    fn default() -> Self {
        HotCornersConfig {
            enabled: true,
            size: DEFAULT_SIZE,
            delay: DEFAULT_DELAY,
            corners: Vec::new(),
        }
    }
}

impl HotCornersConfig {
    /// The delay of `corner`: its own, else the table's.
    pub fn delay_of(&self, corner: &HotCorner) -> u32 {
        corner.delay.unwrap_or(self.delay)
    }

    /// Two entries for the same corner of the same output (or of every
    /// output): the second would never run.
    pub(crate) fn validate(&self, source: &str) -> Result<(), (String, usize)> {
        let headers = super::line_offsets(source, "[[hot_corners.corner]]");
        for (i, c) in self.corners.iter().enumerate() {
            if self.corners[..i]
                .iter()
                .any(|o| o.corner == c.corner && o.on_output == c.on_output)
            {
                let what = match &c.on_output {
                    Some(output) => format!("the {} corner of {output}", corner_name(c.corner)),
                    None => format!("the {} corner", corner_name(c.corner)),
                };
                return Err((
                    format!("{what} has more than one [[hot_corners.corner]] entry"),
                    headers.get(i).copied().unwrap_or(0),
                ));
            }
        }
        Ok(())
    }
}

/// The name of a corner as the file writes it.
pub fn corner_name(corner: Corner) -> &'static str {
    match corner {
        Corner::TopLeft => "top-left",
        Corner::TopRight => "top-right",
        Corner::BottomLeft => "bottom-left",
        Corner::BottomRight => "bottom-right",
    }
}

/// The byte offset of the first `corner = "<name>"` line of `source`
/// (where an entry's error is said).
pub(crate) fn corner_line(source: &str, name: &str) -> Option<usize> {
    let mut pos = 0;
    for line in source.split_inclusive('\n') {
        let t = line.trim_start();
        if let Some(rest) = t.strip_prefix("corner")
            && let Some(value) = rest.trim_start().strip_prefix('=')
            && value.trim().trim_matches(|c| c == '"' || c == '\'') == name
        {
            return Some(pos + (line.len() - t.len()));
        }
        pos += line.len();
    }
    None
}

fn size<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    super::ranged_int(d, "size", 1, MAX_SIZE)
}

fn delay<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    super::ranged_int(d, "delay", 0, MAX_DELAY)
}

/// One `[[hot_corners.corner]]` entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotCorner {
    pub corner: Corner,
    /// Only this output's corner (a connector name such as `DP-1`); every
    /// output's when left out.
    pub on_output: Option<String>,
    /// What runs: any action a key binding can run.
    pub action: Action,
    /// Its own delay, in milliseconds; the table's when left out.
    pub delay: Option<u32>,
    /// Also over a fullscreen window (a game, a film). Off by default.
    pub in_fullscreen: bool,
    /// Also where another monitor continues past the corner (the inner
    /// corners of monitors side by side); there the pointer must stop on
    /// the corner's last pixel before the other monitor. Off by default.
    pub inner: bool,
}

impl HotCorner {
    /// A corner of every output running `action`, with the defaults.
    pub fn new(corner: Corner, action: Action) -> HotCorner {
        HotCorner {
            corner,
            on_output: None,
            action,
            delay: None,
            in_fullscreen: false,
            inner: false,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCorner {
    corner: Corner,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    on_output: Option<String>,
    action: ActionName,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    delay: Option<i64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    in_fullscreen: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    inner: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    command: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    workspace: Option<WorkspaceRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    column: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    output: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    width: Option<SizeChange>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    height: Option<SizeChange>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    layout: Option<LayoutKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mode: Option<Mode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    keyboard_layout: Option<KeyboardLayout>,
}

impl TryFrom<RawCorner> for HotCorner {
    type Error = String;
    fn try_from(r: RawCorner) -> Result<Self, String> {
        let label = match &r.on_output {
            Some(output) => format!("corner \"{}\" of {output}", corner_name(r.corner)),
            None => format!("corner \"{}\"", corner_name(r.corner)),
        };
        let on_output = match r.on_output {
            Some(o) if o.trim().is_empty() => return Err(format!("{label}: on_output must not be empty")),
            Some(o) => Some(o.trim().to_owned()),
            None => None,
        };
        let delay = match r.delay {
            None => None,
            Some(ms) => match u32::try_from(ms) {
                Ok(ms) if ms <= MAX_DELAY => Some(ms),
                _ => return Err(format!("{label}: delay must be between 0 and {MAX_DELAY}, found {ms}")),
            },
        };
        let action = action_of(
            &label,
            RawAction {
                action: r.action,
                command: r.command,
                workspace: r.workspace,
                column: r.column,
                output: r.output,
                width: r.width,
                height: r.height,
                layout: r.layout,
                mode: r.mode,
                keyboard_layout: r.keyboard_layout,
            },
        )?;
        Ok(HotCorner {
            corner: r.corner,
            on_output,
            action,
            delay,
            in_fullscreen: r.in_fullscreen,
            inner: r.inner,
        })
    }
}

impl From<&HotCorner> for RawCorner {
    fn from(c: &HotCorner) -> Self {
        let RawAction {
            action,
            command,
            workspace,
            column,
            output,
            width,
            height,
            layout,
            mode,
            keyboard_layout,
        } = raw_action(&c.action);
        RawCorner {
            corner: c.corner,
            on_output: c.on_output.clone(),
            action,
            delay: c.delay.map(i64::from),
            in_fullscreen: c.in_fullscreen,
            inner: c.inner,
            command,
            workspace,
            column,
            output,
            width,
            height,
            layout,
            mode,
            keyboard_layout,
        }
    }
}

impl<'de> Deserialize<'de> for HotCorner {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        RawCorner::deserialize(d)?.try_into().map_err(de::Error::custom)
    }
}

impl Serialize for HotCorner {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        RawCorner::from(self).serialize(s)
    }
}
