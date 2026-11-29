//! `[frames]` of `metator.toml`: the server-side window frames (border, title
//! bar, buttons) and `[[frames.rules]]`, which turn them on or off per window.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

use super::rules::Pattern;

/// What a tiled window's frame shows. Floating windows, and every window in
/// stacking mode, get the whole frame (border and title bar).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TiledFrame {
    /// The border only.
    #[default]
    Border,
    /// The border and the title bar.
    Title,
    /// Nothing.
    None,
}

/// A button of the title bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FrameButton {
    Close,
    Maximize,
    Minimize,
}

impl FrameButton {
    /// Every button, in the order they are documented.
    pub const ALL: [FrameButton; 3] = [
        FrameButton::Close,
        FrameButton::Maximize,
        FrameButton::Minimize,
    ];

    /// The name used in the file.
    pub const fn name(self) -> &'static str {
        match self {
            FrameButton::Close => "close",
            FrameButton::Maximize => "maximize",
            FrameButton::Minimize => "minimize",
        }
    }
}

impl FromStr for FrameButton {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        FrameButton::ALL
            .into_iter()
            .find(|b| b.name() == s)
            .ok_or_else(|| {
                let known: Vec<&str> = FrameButton::ALL.iter().map(|b| b.name()).collect();
                format!("unknown frame button \"{s}\" (known: {})", known.join(", "))
            })
    }
}

impl fmt::Display for FrameButton {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// The buttons of the title bar, written `"LEFT:RIGHT"`: each side is a
/// comma list of button names from left to right, and either side may be
/// empty (`":close"`, `"close:"`, `":"`). A button may appear once on both
/// sides together. Spaces around a name are allowed; the canonical form,
/// which is what is serialised, has none (`":minimize,maximize,close"`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FrameButtons {
    /// The buttons at the left end of the title bar, from left to right.
    pub left: Vec<FrameButton>,
    /// The buttons at the right end of the title bar, from left to right.
    pub right: Vec<FrameButton>,
}

impl FrameButtons {
    /// Whether the title bar has `button` on either side.
    pub fn contains(&self, button: FrameButton) -> bool {
        self.left.contains(&button) || self.right.contains(&button)
    }
}

impl FromStr for FrameButtons {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        let Some((left, right)) = s.split_once(':') else {
            return Err(format!(
                "buttons \"{s}\" has no \":\" (expected LEFT:RIGHT, such as \":minimize,maximize,close\")"
            ));
        };
        if right.contains(':') {
            return Err(format!(
                "buttons \"{s}\" has more than one \":\" (expected LEFT:RIGHT)"
            ));
        }
        let mut seen: Vec<FrameButton> = Vec::new();
        let mut side = |list: &str| -> Result<Vec<FrameButton>, String> {
            let mut out = Vec::new();
            if list.trim().is_empty() {
                return Ok(out);
            }
            for name in list.split(',').map(str::trim) {
                if name.is_empty() {
                    return Err(format!(
                        "buttons \"{s}\" has an empty name (a comma too many)"
                    ));
                }
                let b: FrameButton = name.parse()?;
                if seen.contains(&b) {
                    return Err(format!(
                        "frame button \"{b}\" is listed more than once in buttons \"{s}\""
                    ));
                }
                seen.push(b);
                out.push(b);
            }
            Ok(out)
        };
        let left = side(left)?;
        let right = side(right)?;
        Ok(FrameButtons { left, right })
    }
}

impl fmt::Display for FrameButtons {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let join =
            |list: &[FrameButton]| list.iter().map(|b| b.name()).collect::<Vec<_>>().join(",");
        write!(f, "{}:{}", join(&self.left), join(&self.right))
    }
}

impl Serialize for FrameButtons {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for FrameButtons {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?.parse().map_err(de::Error::custom)
    }
}

/// One entry of `[[frames.rules]]`. It matches like a `[[rules]]` entry
/// (every matcher it has must match; at least one is required) and says
/// whether a matching window gets a server-side frame.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrameRule {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_id: Option<Pattern>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<Pattern>,
    /// `true`: a frame even if the window would rather draw its own;
    /// `false`: no frame from metator.
    pub frame: bool,
}

fn title_height<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    super::ranged_int(d, "title_height", 16, 96)
}

/// The `[frames]` table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FramesConfig {
    /// Server-side frames at all. Off, no window gets one and `rules` is not
    /// consulted.
    pub enabled: bool,
    /// What the frame of a tiled window shows.
    pub tiled: TiledFrame,
    /// Height of the title bar in logical pixels, 16 to 96.
    #[serde(deserialize_with = "title_height")]
    pub title_height: u32,
    pub buttons: FrameButtons,
    /// Per-window choices, in the order written; every matching rule applies,
    /// a later one overriding an earlier one.
    pub rules: Vec<FrameRule>,
}

impl Default for FramesConfig {
    fn default() -> Self {
        FramesConfig {
            enabled: true,
            tiled: TiledFrame::Border,
            title_height: 32,
            buttons: FrameButtons {
                left: Vec::new(),
                right: vec![
                    FrameButton::Minimize,
                    FrameButton::Maximize,
                    FrameButton::Close,
                ],
            },
            rules: Vec::new(),
        }
    }
}

impl FramesConfig {
    /// Checks that cannot be expressed per field. Returns the message and the
    /// byte offset in `source` to report it at.
    pub(crate) fn validate(&self, source: &str) -> Result<(), (String, usize)> {
        let headers = super::line_offsets(source, "[[frames.rules]]");
        for (i, r) in self.rules.iter().enumerate() {
            if r.app_id.is_none() && r.title.is_none() {
                return Err((
                    "a [[frames.rules]] entry needs at least one of app_id or title (use app_id = \"*\" to match every window)"
                        .to_owned(),
                    headers.get(i).copied().unwrap_or(0),
                ));
            }
        }
        Ok(())
    }
}
