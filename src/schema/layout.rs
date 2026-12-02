//! `[layout]` of `metator.toml`: the layouts of tiling mode, which one new
//! workspaces start with, what `next-layout` goes through, and the
//! parameters of the layouts that have any. Also the layout-related values
//! used elsewhere (`[columns]`, `[[workspaces]]`, `[[rules]]`, `set-layout`).
//!
//! Scrolling columns are a mode of their own (`mode = "scrolling"`), not a
//! layout of tiling mode; `"columns"` is still a [`LayoutKind`] because
//! files written before say it (`set-layout`, rules, named workspaces, and
//! `[layout] default` and `cycle`, which [`crate::MetatorConfig::resolve`]
//! reads as they were meant).

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};

/// The arrangements a workspace can have: scrolling columns (scrolling
/// mode) and the layouts of tiling mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LayoutKind {
    /// Scrolling columns: the arrangement of scrolling mode. Where a file
    /// names it as a layout (`set-layout`, a rule, a named workspace) it
    /// means scrolling mode, or no tiling layout of its own.
    Columns,
    /// A master area beside a stack: the default layout of tiling mode.
    #[default]
    MasterStack,
    /// One window shown at a time.
    Monocle,
    /// Rows and columns of equal cells.
    Grid,
    /// Each window takes a share of what is left, turning round inwards.
    Spiral,
    /// Like `Spiral`, always splitting towards the bottom right.
    Dwindle,
}

impl LayoutKind {
    /// Every name `set-layout` takes: scrolling columns, then the tiling
    /// layouts.
    pub const ALL: [LayoutKind; 6] = [
        LayoutKind::Columns,
        LayoutKind::MasterStack,
        LayoutKind::Monocle,
        LayoutKind::Grid,
        LayoutKind::Spiral,
        LayoutKind::Dwindle,
    ];

    /// The layouts of tiling mode, in the order `next-layout` goes through
    /// them by default.
    pub const TILING: [LayoutKind; 5] = [
        LayoutKind::MasterStack,
        LayoutKind::Monocle,
        LayoutKind::Grid,
        LayoutKind::Spiral,
        LayoutKind::Dwindle,
    ];

    /// A layout of tiling mode (every one but scrolling columns).
    pub const fn is_tiling(self) -> bool {
        !matches!(self, LayoutKind::Columns)
    }

    /// The name used in the file.
    pub const fn name(self) -> &'static str {
        match self {
            LayoutKind::Columns => "columns",
            LayoutKind::MasterStack => "master-stack",
            LayoutKind::Monocle => "monocle",
            LayoutKind::Grid => "grid",
            LayoutKind::Spiral => "spiral",
            LayoutKind::Dwindle => "dwindle",
        }
    }
}

impl std::fmt::Display for LayoutKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

/// The side of the area the master windows take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Orientation {
    #[default]
    Left,
    Top,
    Right,
    Bottom,
}

/// Where the scrolling-columns view goes for the active column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Centre {
    /// Scroll as little as possible.
    #[default]
    Never,
    /// Keep the active column in the middle, also at the ends of the strip.
    Always,
    /// Centre it only when it would not be shown whole otherwise.
    OnOverflow,
}

/// The smallest and largest ratio of a split, as the layouts keep it.
pub const MIN_RATIO: f64 = 0.1;
pub const MAX_RATIO: f64 = 0.9;
/// The most master windows (`increase-masters` stops there too).
pub const MAX_MASTERS: u32 = 64;
/// The most widths `cycle-column-width` goes through.
pub const MAX_PRESETS: usize = 8;

fn ratio<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    super::ranged(d, "ratio", MIN_RATIO, MAX_RATIO)
}

fn masters<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    super::ranged_int(d, "masters", 0, MAX_MASTERS)
}

/// The `[layout.master_stack]` table: a master area beside a stack.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MasterStackConfig {
    /// The master area's share of the area, 0.1 to 0.9.
    #[serde(deserialize_with = "ratio")]
    pub ratio: f64,
    /// How many windows the master area holds, 0 to 64.
    #[serde(deserialize_with = "masters")]
    pub masters: u32,
    /// The side the master area is on.
    pub orientation: Orientation,
}

impl Default for MasterStackConfig {
    fn default() -> Self {
        MasterStackConfig {
            ratio: 0.55,
            masters: 1,
            orientation: Orientation::Left,
        }
    }
}

/// The `[layout.spiral]` table: spiral and dwindle.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SpiralConfig {
    /// Each split's share for the window it gives, 0.1 to 0.9.
    #[serde(deserialize_with = "ratio")]
    pub ratio: f64,
}

impl Default for SpiralConfig {
    fn default() -> Self {
        SpiralConfig { ratio: 0.5 }
    }
}

/// The most room `[layout.struts]` keeps on one side, in logical pixels.
pub const MAX_STRUT: u32 = 2048;

fn strut<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    super::ranged_int(d, "a strut", 0, MAX_STRUT)
}

/// The `[layout.struts]` table: room kept free at each side of every
/// output, in logical pixels, beside what panels reserve (their exclusive
/// zones): windows are laid out in what is left. 0 to 2048 each; a shell
/// can ask for more of its own while it runs (metator's `set-struts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StrutsConfig {
    #[serde(deserialize_with = "strut")]
    pub left: u32,
    #[serde(deserialize_with = "strut")]
    pub top: u32,
    #[serde(deserialize_with = "strut")]
    pub right: u32,
    #[serde(deserialize_with = "strut")]
    pub bottom: u32,
}

/// The `[layout]` table: tiling mode's layouts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LayoutConfig {
    /// The tiling layout new workspaces get (shown in tiling mode). Once
    /// loaded, never `Columns` (a file that says it means scrolling mode:
    /// [`crate::MetatorConfig::resolve`]).
    pub default: LayoutKind,
    /// What `next-layout` and `previous-layout` go through in tiling mode,
    /// in order: at least one layout, each at most once. Once loaded,
    /// without `Columns` (accepted in the file and left out).
    #[serde(deserialize_with = "cycle")]
    pub cycle: Vec<LayoutKind>,
    pub master_stack: MasterStackConfig,
    pub spiral: SpiralConfig,
    /// Room kept free at the sides of every output, in every mode.
    pub struts: StrutsConfig,
}

impl Default for LayoutConfig {
    fn default() -> Self {
        LayoutConfig {
            default: LayoutKind::MasterStack,
            cycle: LayoutKind::TILING.to_vec(),
            master_stack: MasterStackConfig::default(),
            spiral: SpiralConfig::default(),
            struts: StrutsConfig::default(),
        }
    }
}

fn cycle<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<LayoutKind>, D::Error> {
    let list = Vec::<LayoutKind>::deserialize(d)?;
    if list.is_empty() {
        return Err(D::Error::custom(
            "cycle must not be empty (list at least one layout, or leave the key out for all of them)",
        ));
    }
    for (i, kind) in list.iter().enumerate() {
        if list[..i].contains(kind) {
            return Err(D::Error::custom(format!(
                "layout \"{kind}\" is listed more than once in cycle"
            )));
        }
    }
    Ok(list)
}

/// `[columns] presets`: 1 to 8 widths, each 0.1 to 1, each larger than the
/// one before.
pub(crate) fn presets<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<f64>, D::Error> {
    let list = Vec::<f64>::deserialize(d)?;
    if list.is_empty() {
        return Err(D::Error::custom(
            "presets must not be empty (list at least one width, or leave the key out for the defaults)",
        ));
    }
    if list.len() > MAX_PRESETS {
        return Err(D::Error::custom(format!(
            "presets takes at most {MAX_PRESETS} widths, found {}",
            list.len()
        )));
    }
    for (i, w) in list.iter().enumerate() {
        if !(w.is_finite() && (0.1..=1.0).contains(w)) {
            return Err(D::Error::custom(format!(
                "presets must be between 0.1 and 1, found {w}"
            )));
        }
        if i > 0 && *w <= list[i - 1] {
            return Err(D::Error::custom(format!(
                "presets must be ascending, each larger than the one before; found {w} after {}",
                list[i - 1]
            )));
        }
    }
    Ok(list)
}
