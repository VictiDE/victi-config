//! `[stacking]` and `[[workspaces]]` of `metator.toml`: snapping and magnetic
//! edges of free windows, remembered sizes and places, and named workspaces.
//! Also the zones of a snap (`snap = "left"` in a rule).

use std::path::PathBuf;

use serde::{Deserialize, Deserializer, Serialize};

use super::layout::LayoutKind;

/// Where a free window snaps to: a half, a quarter or the whole of the
/// usable area of its output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SnapZone {
    Left,
    Right,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    /// The whole usable area.
    Maximize,
}

fn snap_edge<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    super::ranged_int(d, "snap_edge", 0, 256)
}

fn snap_corner<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    super::ranged(d, "snap_corner", 0.0, 0.5)
}

fn magnet<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    super::ranged_int(d, "magnet", 0, 256)
}

/// The `[stacking]` table: free windows (stacking mode, floating windows).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StackingConfig {
    /// Snapping by dragging a window against an output's edge.
    pub snap: bool,
    /// How near the edge the pointer must be, in logical pixels, 0 to 256.
    #[serde(deserialize_with = "snap_edge")]
    pub snap_edge: u32,
    /// The part of a side edge's height, at its top and at its bottom, that
    /// makes a quarter instead of a half; 0 to 0.5.
    #[serde(deserialize_with = "snap_corner")]
    pub snap_corner: f64,
    /// How near (logical pixels, 0 to 256) an edge must come to another to
    /// stick to it while a window moves or resizes; 0 turns magnetic edges off.
    #[serde(deserialize_with = "magnet")]
    pub magnet: u32,
    /// Keep the size and place of free windows per app id.
    pub remember: bool,
    /// Where they are kept between runs; empty keeps them in memory only. A
    /// leading `~/` is the home directory. See [`StackingConfig::state_path`].
    pub state_file: String,
}

impl Default for StackingConfig {
    fn default() -> Self {
        StackingConfig {
            snap: true,
            snap_edge: 8,
            snap_corner: 0.25,
            magnet: 12,
            remember: true,
            state_file: String::new(),
        }
    }
}

impl StackingConfig {
    /// `state_file` as a path: none when it is empty, with a leading `~/`
    /// replaced by `$HOME/` (as is, if `HOME` is not set).
    pub fn state_path(&self) -> Option<PathBuf> {
        let file = self.state_file.trim();
        if file.is_empty() {
            return None;
        }
        if let Some(rest) = file.strip_prefix("~/")
            && let Some(home) = std::env::var_os("HOME").filter(|h| !h.is_empty())
        {
            return Some(PathBuf::from(home).join(rest));
        }
        Some(PathBuf::from(file))
    }
}

/// The most workspaces `[fixed_workspaces] count` takes.
pub const MAX_FIXED_WORKSPACES: u32 = 99;

fn fixed_count<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    super::ranged_int(d, "count", 0, MAX_FIXED_WORKSPACES)
}

/// The `[fixed_workspaces]` table: a fixed set of numbered workspaces
/// instead of dynamic ones. (Not `[workspaces]`: that name is the list of
/// named workspaces, `[[workspaces]]`, and TOML cannot have both.)
///
/// `count = 0` (the default) keeps workspaces dynamic: each output has its
/// own, an empty one is always at the end, and empty ones go once left.
/// `count = N` gives the desktop exactly N workspaces, numbered 1 to N
/// across all outputs, as Hyprland numbers them: each lives on one output
/// (an output that appears takes the lowest-numbered empty one no output
/// shows),
/// empty ones stay, and `focus-workspace N` always shows workspace N where
/// it is, focusing its output. Named workspaces then name the numbered
/// ones, in order (the first `[[workspaces]]` names workspace 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FixedWorkspacesConfig {
    /// 0 to 99; 0 is dynamic workspaces.
    #[serde(deserialize_with = "fixed_count")]
    pub count: u32,
}

/// One entry of `[[workspaces]]`: a named workspace, made at the top of its
/// output when the output appears and kept when it is empty.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceConfig {
    /// Its name, which `focus-workspace` takes: not empty, not a number
    /// (numbers are the other way to name a workspace), unique.
    #[serde(deserialize_with = "name")]
    pub name: String,
    /// The output it is made on, by connector name; without one, the first
    /// output that has none of the named workspaces yet.
    #[serde(default, deserialize_with = "opt_output", skip_serializing_if = "Option::is_none")]
    pub output: Option<String>,
    /// Its layout, if not `[layout] default`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<LayoutKind>,
}

fn name<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let v = super::non_empty(d, "name")?;
    check_name(&v).map_err(serde::de::Error::custom)?;
    Ok(v)
}

/// What a workspace name must be: a word that is not a number.
pub(crate) fn check_name(name: &str) -> Result<(), String> {
    if name.bytes().all(|b| b.is_ascii_digit()) {
        Err(format!(
            "workspace name \"{name}\" is a number; numbers count workspaces, a name must be a word"
        ))
    } else {
        Ok(())
    }
}

fn opt_output<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    super::non_empty_opt(d, "output")
}

/// Checks the workspaces together: names are unique. Returns the message and
/// the byte offset of the second use.
pub(crate) fn validate(list: &[WorkspaceConfig], source: &str) -> Result<(), (String, usize)> {
    let headers = super::line_offsets(source, "[[workspaces]]");
    for (i, w) in list.iter().enumerate() {
        if list[..i].iter().any(|o| o.name == w.name) {
            let start = headers.get(i).copied().unwrap_or(0);
            let end = headers.get(i + 1).copied().unwrap_or(source.len());
            let offset = super::line_offsets(&source[start..end], "name")
                .first()
                .map_or(start, |o| start + o);
            return Err((format!("workspace name \"{}\" is used more than once", w.name), offset));
        }
    }
    Ok(())
}
