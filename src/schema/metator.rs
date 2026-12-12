//! `metator.toml`: the window manager's mode, layout and key bindings.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

use super::frames::FramesConfig;
use super::layout::{Centre, LayoutConfig, LayoutKind};
use super::rules::Rule;
use super::workspaces::{StackingConfig, WorkspaceConfig};

/// How the windows are arranged: one value for the whole system. `mode` of
/// `metator.toml` is the one at start (and a changed `mode` applies when the
/// file is read again).
///
/// Before there was a scrolling mode, scrolling columns were a layout of
/// tiling mode (the default one), so `mode = "tiling"` with `[layout]
/// default = "columns"` or no `[layout] default` (every file written then,
/// unless it chose another layout) means `Scrolling` now:
/// [`MetatorConfig::resolve`] reads it so.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    /// Scrolling columns on an endless strip (`[columns]`).
    #[default]
    Scrolling,
    /// Tiling layouts (`[layout]`): master and stack, monocle, grid, spiral,
    /// dwindle, scripted ones.
    Tiling,
    /// Free windows (`[stacking]`).
    Stacking,
}

impl Mode {
    /// Every mode, in the order `toggle-mode` goes through them.
    pub const ALL: [Mode; 3] = [Mode::Scrolling, Mode::Tiling, Mode::Stacking];

    /// The name used in the file (and by metator's socket).
    pub const fn name(self) -> &'static str {
        match self {
            Mode::Scrolling => "scrolling",
            Mode::Tiling => "tiling",
            Mode::Stacking => "stacking",
        }
    }

    /// The mode `toggle-mode` goes to: scrolling, tiling, stacking, and
    /// scrolling again.
    pub const fn next(self) -> Mode {
        match self {
            Mode::Scrolling => Mode::Tiling,
            Mode::Tiling => Mode::Stacking,
            Mode::Stacking => Mode::Scrolling,
        }
    }
}

impl fmt::Display for Mode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Parameters of the scrolling-columns layout.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ColumnsConfig {
    /// Width of a new column as a fraction of the usable width, 0.1 to 1.0.
    #[serde(deserialize_with = "width")]
    pub default_width: f64,
    /// Space between columns and between windows in a column, in logical pixels.
    #[serde(deserialize_with = "gap")]
    pub gap: f64,
    /// Space between the layout and the screen edge, in logical pixels.
    #[serde(deserialize_with = "gap")]
    pub outer_gap: f64,
    /// Where the view goes for the active column.
    pub centre: Centre,
    /// A workspace with a single column shows it in the middle, whatever
    /// `centre` says.
    pub centre_single: bool,
    /// The widths `cycle-column-width` goes through, as fractions of the
    /// usable width: 1 to 8, each 0.1 to 1, ascending.
    #[serde(deserialize_with = "super::layout::presets")]
    pub presets: Vec<f64>,
}

fn width<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    super::ranged(d, "default_width", 0.1, 1.0)
}

fn gap<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    super::ranged(d, "gap", 0.0, 512.0)
}

impl Default for ColumnsConfig {
    fn default() -> Self {
        ColumnsConfig {
            default_width: 0.5,
            gap: 8.0,
            outer_gap: 8.0,
            centre: Centre::Never,
            centre_single: false,
            presets: vec![1.0 / 3.0, 0.5, 2.0 / 3.0, 1.0],
        }
    }
}

/// Modifier keys of a chord.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct Modifiers(u8);

impl Modifiers {
    pub const NONE: Modifiers = Modifiers(0);
    pub const SUPER: Modifiers = Modifiers(1);
    pub const CTRL: Modifiers = Modifiers(2);
    pub const ALT: Modifiers = Modifiers(4);
    pub const SHIFT: Modifiers = Modifiers(8);

    pub const fn contains(self, other: Modifiers) -> bool {
        self.0 & other.0 == other.0
    }
    pub const fn union(self, other: Modifiers) -> Modifiers {
        Modifiers(self.0 | other.0)
    }
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
    pub const fn has_super(self) -> bool {
        self.contains(Modifiers::SUPER)
    }
    pub const fn has_ctrl(self) -> bool {
        self.contains(Modifiers::CTRL)
    }
    pub const fn has_alt(self) -> bool {
        self.contains(Modifiers::ALT)
    }
    pub const fn has_shift(self) -> bool {
        self.contains(Modifiers::SHIFT)
    }
}

const MODIFIER_NAMES: [(&str, Modifiers); 4] = [
    ("Super", Modifiers::SUPER),
    ("Ctrl", Modifiers::CTRL),
    ("Alt", Modifiers::ALT),
    ("Shift", Modifiers::SHIFT),
];

/// Named keys accepted in a chord, with their xkb keysym values
/// (`XKB_KEY_*` in `xkbcommon-keysyms.h`). This is the one table of key
/// names: the chord parser validates against it and [`Chord::keysym`] reads
/// it. Names are matched case-insensitively. Letters, digits and F1 to F24
/// are not listed; they follow from their code.
const KEYS: &[(&str, u32)] = &[
    ("Return", 0xff0d),
    ("Escape", 0xff1b),
    ("Tab", 0xff09),
    ("Space", 0x0020),
    ("BackSpace", 0xff08),
    ("Delete", 0xffff),
    ("Insert", 0xff63),
    ("Home", 0xff50),
    ("End", 0xff57),
    ("Page_Up", 0xff55),
    ("Page_Down", 0xff56),
    ("Left", 0xff51),
    ("Right", 0xff53),
    ("Up", 0xff52),
    ("Down", 0xff54),
    ("Print", 0xff61),
    ("comma", 0x002c),
    ("period", 0x002e),
    ("minus", 0x002d),
    ("equal", 0x003d),
    ("plus", 0x002b),
    ("slash", 0x002f),
    ("backslash", 0x005c),
    ("semicolon", 0x003b),
    ("apostrophe", 0x0027),
    ("grave", 0x0060),
    ("bracketleft", 0x005b),
    ("bracketright", 0x005d),
    ("XF86AudioRaiseVolume", 0x1008_ff13),
    ("XF86AudioLowerVolume", 0x1008_ff11),
    ("XF86AudioMute", 0x1008_ff12),
    ("XF86AudioMicMute", 0x1008_ffb2),
    ("XF86AudioPlay", 0x1008_ff14),
    ("XF86AudioPause", 0x1008_ff31),
    ("XF86AudioNext", 0x1008_ff17),
    ("XF86AudioPrev", 0x1008_ff16),
    ("XF86AudioMedia", 0x1008_ff32),
    ("XF86MonBrightnessUp", 0x1008_ff02),
    ("XF86MonBrightnessDown", 0x1008_ff03),
];

/// The keysym of the first function key, `XKB_KEY_F1`. F1 to F35 are
/// consecutive.
const KEYSYM_F1: u32 = 0xffbe;

/// A key chord: modifiers plus one key, written like `Super+Shift+Return`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Chord {
    pub modifiers: Modifiers,
    /// Canonical XKB-style key name, e.g. `Q`, `Return`, `F5`.
    pub key: String,
}

impl Chord {
    /// The names a key can be written with, other than a letter, a digit or
    /// F1 to F24 (which follow from their code): the table `keysym` reads.
    pub fn key_names() -> impl Iterator<Item = &'static str> {
        KEYS.iter().map(|(name, _)| *name)
    }

    fn canonical_key(name: &str) -> Option<String> {
        let mut chars = name.chars();
        if let (Some(c), None) = (chars.next(), chars.next()) {
            return c.is_ascii_alphanumeric().then(|| c.to_ascii_uppercase().to_string());
        }
        if let Some(n) = name.strip_prefix(['F', 'f']).and_then(|n| n.parse::<u8>().ok())
            && (1..=24).contains(&n)
            && !name[1..].starts_with('0')
        {
            return Some(format!("F{n}"));
        }
        KEYS.iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(k, _)| (*k).to_owned())
    }

    /// The xkb keysym of the key, as a plain number (`XKB_KEY_*`).
    ///
    /// Letters give the lower-case keysym (`Q` is 0x71) and digits their
    /// code point; `Shift` is a modifier of the chord, not part of the key.
    /// A `Chord` built by hand with a key name the parser would reject gives
    /// 0, `XKB_KEY_NoSymbol`.
    pub fn keysym(&self) -> u32 {
        let key = self.key.as_str();
        let mut chars = key.chars();
        if let (Some(c), None) = (chars.next(), chars.next()) {
            return if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase() as u32
            } else {
                0
            };
        }
        if let Some(n) = key.strip_prefix('F').and_then(|n| n.parse::<u32>().ok()) {
            return if (1..=24).contains(&n) { KEYSYM_F1 + n - 1 } else { 0 };
        }
        KEYS.iter().find(|(k, _)| *k == key).map_or(0, |(_, sym)| *sym)
    }
}

impl FromStr for Chord {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        let parts: Vec<&str> = s.split('+').map(str::trim).collect();
        let (key, mods) = parts.split_last().expect("split yields one part");
        if key.is_empty() {
            return Err(format!("chord \"{s}\" has no key (expected e.g. \"Super+Q\")"));
        }
        let mut modifiers = Modifiers::NONE;
        for m in mods {
            let (_, bit) = MODIFIER_NAMES
                .iter()
                .find(|(n, _)| n.eq_ignore_ascii_case(m))
                .ok_or_else(|| {
                    format!("unknown modifier \"{m}\" in chord \"{s}\", expected one of Super, Ctrl, Alt, Shift")
                })?;
            if modifiers.contains(*bit) {
                return Err(format!("modifier \"{m}\" is repeated in chord \"{s}\""));
            }
            modifiers = modifiers.union(*bit);
        }
        let key = Chord::canonical_key(key).ok_or_else(|| {
            format!(
                "unknown key name \"{key}\" in chord \"{s}\" (use a letter, a digit, F1 to F24, or one of: {})",
                Chord::key_names().collect::<Vec<_>>().join(", ")
            )
        })?;
        Ok(Chord { modifiers, key })
    }
}

impl fmt::Display for Chord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (name, bit) in MODIFIER_NAMES {
            if self.modifiers.contains(bit) {
                write!(f, "{name}+")?;
            }
        }
        f.write_str(&self.key)
    }
}

impl Serialize for Chord {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Chord {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?.parse().map_err(de::Error::custom)
    }
}

/// What a binding does. New actions are added as variants; actions with
/// arguments carry them as fields (see `Spawn`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    CloseWindow,
    FocusLeft,
    FocusRight,
    FocusUp,
    FocusDown,
    MoveColumnLeft,
    MoveColumnRight,
    /// The next mode: scrolling, tiling, stacking, scrolling again.
    ToggleMode,
    /// Switch to this mode. Written `action = "set-mode"`, `mode =
    /// "scrolling"` (or `"tiling"`, `"stacking"`).
    SetMode {
        mode: Mode,
    },
    ToggleFloating,
    SwitchWorkspaceUp,
    SwitchWorkspaceDown,
    ConsumeIntoColumnLeft,
    ConsumeIntoColumnRight,
    ExpelFromColumn,
    GrowColumn,
    ShrinkColumn,
    MoveWindowToWorkspaceUp,
    MoveWindowToWorkspaceDown,
    FocusOutputLeft,
    FocusOutputRight,
    ToggleMaximize,
    ToggleFullscreen,
    MoveWindowToOutputLeft,
    MoveWindowToOutputRight,
    /// Open the window switcher, or move its selection to the next window
    /// while it is open.
    SwitcherNext,
    /// Like `SwitcherNext`, towards the previous window.
    SwitcherPrevious,
    /// Open or leave the overview: every workspace of each monitor zoomed
    /// out (`[overview]`).
    ToggleOverview,
    /// Show workspace `workspace` (counting from 1) on the focused output.
    FocusWorkspace {
        workspace: u32,
    },
    /// Show the named workspace (`[[workspaces]]`), wherever it is.
    /// Written `action = "focus-workspace"`, `workspace = "web"`.
    FocusWorkspaceNamed {
        name: String,
    },
    /// Tiling mode: the next layout of `[layout] cycle` on the focused
    /// workspace (in scrolling and stacking mode nothing).
    NextLayout,
    PreviousLayout,
    /// Give the focused workspace this tiling layout, switching to tiling
    /// mode if it is not on; `"columns"` switches to scrolling mode.
    SetLayout {
        layout: LayoutKind,
    },
    /// Swap the focused window with its neighbour on that side (in the
    /// scrolling columns, `move-column-left` and `-right` do the same
    /// sideways).
    SwapLeft,
    SwapRight,
    SwapUp,
    SwapDown,
    /// Master and stack: one more or one fewer window in the master area.
    IncreaseMasters,
    DecreaseMasters,
    /// Turn the master area, or the first split of a spiral, a quarter.
    RotateLayout,
    /// The focused column takes the next, or the previous, width of
    /// `[columns] presets`.
    CycleColumnWidth,
    CycleColumnWidthBack,
    /// Show the windows of the focused column as tabs, or as a stack again.
    ToggleTabbedColumn,
    /// Centre the focused column once.
    CentreColumn,
    MoveColumnToWorkspaceUp,
    MoveColumnToWorkspaceDown,
    MoveColumnToOutputLeft,
    MoveColumnToOutputRight,
    /// Snap the focused free window to a half, a quarter, the whole area,
    /// or back, from where it is.
    SnapLeft,
    SnapRight,
    SnapUp,
    SnapDown,
    /// Keep the focused window above the others, or not.
    ToggleAlwaysOnTop,
    /// Show the focused window on every workspace of its output, or on its own.
    ToggleOnAllWorkspaces,
    /// Move the focused output's shown workspace to the output on that side.
    MoveWorkspaceToOutputLeft,
    MoveWorkspaceToOutputRight,
    /// Back and forth: show the workspace this output showed before.
    FocusWorkspacePrevious,
    /// Hide the focused window in the scratchpad.
    MoveToScratchpad,
    /// Bring the scratchpad window where the focus is, or hide it again.
    ToggleScratchpad,
    /// Focus the first column of the strip (other layouts: the first window).
    FocusColumnFirst,
    /// Focus the last column of the strip (other layouts: the last window).
    FocusColumnLast,
    /// Focus the column to the right; from the last, the first.
    FocusColumnRightOrFirst,
    /// Focus the column to the left; from the first, the last.
    FocusColumnLeftOrLast,
    /// Focus the window to the left; with none, the output to the left.
    FocusLeftOrOutput,
    FocusRightOrOutput,
    FocusUpOrOutput,
    FocusDownOrOutput,
    /// Focus the window above; with none, the workspace above.
    FocusUpOrWorkspace,
    FocusDownOrWorkspace,
    /// Focus the window below; with none, the one to the left.
    FocusDownOrLeft,
    FocusDownOrRight,
    FocusUpOrLeft,
    FocusUpOrRight,
    /// Focus the window below; from the bottom of the column, its top.
    FocusDownOrTop,
    FocusUpOrBottom,
    /// Focus the top (or bottom) window of the focused column.
    FocusWindowTop,
    FocusWindowBottom,
    /// Focus the window that had focus before the focused one, on its workspace.
    FocusWindowPrevious,
    /// Tiling mode: focus the topmost floating window, the tiled one, or the other of the two.
    FocusFloating,
    FocusTiling,
    SwitchFocusFloatingTiling,
    /// Float the focused window, or tile it (`toggle-floating` without the toggle).
    MoveWindowToFloating,
    MoveWindowToTiling,
    /// Move the focused column to the start (or end) of the strip.
    MoveColumnToFirst,
    MoveColumnToLast,
    /// Move the focused window up in its column; from the top, to the workspace above.
    MoveWindowUpOrToWorkspaceUp,
    MoveWindowDownOrToWorkspaceDown,
    /// Move the focused column left; from the strip's start, to the output on the left.
    MoveColumnLeftOrToOutputLeft,
    MoveColumnRightOrToOutputRight,
    /// The focused window leaves its column for a new one on that side, or, alone, joins the column there.
    ConsumeOrExpelLeft,
    ConsumeOrExpelRight,
    /// Centre the columns shown whole together.
    CentreVisibleColumns,
    /// The focused column takes the width the other columns shown whole leave free.
    ExpandColumnToAvailableWidth,
    /// The windows of the focused column share its height equally again.
    ResetWindowHeight,
    /// Move the shown workspace one place up (or down) on its output.
    MoveWorkspaceUp,
    MoveWorkspaceDown,
    /// Focus the output above, below, next or previous (by position: left to right, top to bottom, round).
    FocusOutputUp,
    FocusOutputDown,
    FocusOutputNext,
    FocusOutputPrevious,
    /// Move the focused window to the output above, below, next or previous.
    MoveWindowToOutputUp,
    MoveWindowToOutputDown,
    MoveWindowToOutputNext,
    MoveWindowToOutputPrevious,
    /// Move the focused column to the output above, below, next or previous.
    MoveColumnToOutputUp,
    MoveColumnToOutputDown,
    MoveColumnToOutputNext,
    MoveColumnToOutputPrevious,
    /// Move the shown workspace to the output above, below, next or previous.
    MoveWorkspaceToOutputUp,
    MoveWorkspaceToOutputDown,
    MoveWorkspaceToOutputNext,
    MoveWorkspaceToOutputPrevious,
    /// Focus column N of the strip, from 1 (other layouts: window N).
    /// Written `action = "focus-column"`, `column = N`.
    FocusColumn {
        column: u32,
    },
    /// Move the focused column to place N of the strip, from 1. Written
    /// `action = "move-column-to-index"`, `column = N`.
    MoveColumnToIndex {
        column: u32,
    },
    /// Move the focused window to workspace N of its output (from 1), and
    /// follow it. Written `action = "move-window-to-workspace"`,
    /// `workspace = N`.
    MoveWindowToWorkspace {
        workspace: u32,
    },
    /// The same to a named workspace, wherever it is (`workspace = "web"`).
    MoveWindowToWorkspaceNamed {
        name: String,
    },
    /// Move the focused column to workspace N of its output (from 1), and
    /// follow it. Written `action = "move-column-to-workspace"`,
    /// `workspace = N`.
    MoveColumnToWorkspace {
        workspace: u32,
    },
    /// The same to a named workspace (`workspace = "web"`).
    MoveColumnToWorkspaceNamed {
        name: String,
    },
    /// Move the shown workspace to place N of its output, from 1. Written
    /// `action = "move-workspace-to-index"`, `workspace = N`.
    MoveWorkspaceToIndex {
        workspace: u32,
    },
    /// Focus the output with this connector name. Written
    /// `action = "focus-output"`, `output = "DP-1"`.
    FocusOutputNamed {
        output: String,
    },
    /// Move the focused window to the output with this connector name
    /// (`action = "move-window-to-output"`, `output = "DP-1"`).
    MoveWindowToOutputNamed {
        output: String,
    },
    /// Move the focused column there (`action = "move-column-to-output"`).
    MoveColumnToOutputNamed {
        output: String,
    },
    /// Move the shown workspace there (`action = "move-workspace-to-output"`).
    MoveWorkspaceToOutputNamed {
        output: String,
    },
    /// Set the focused column's width, or change it: `width = "50%"`,
    /// `"+10%"`, `"-10%"` of the usable width (other layouts: the share
    /// across of the focused window's part).
    SetColumnWidth {
        width: SizeChange,
    },
    /// Set the focused window's share of its column's height, or change
    /// it: `height = "50%"`, `"+10%"`, `"-10%"`.
    SetWindowHeight {
        height: SizeChange,
    },
    /// Switch the keyboard to its next layout, or to one by number (xkb's
    /// groups: `[input.keyboard] layout` of limen.toml, `"us,de"`). Written
    /// `action = "switch-layout"`, with `keyboard_layout = "next"` (the
    /// default) or `keyboard_layout = N` (from 0).
    SwitchKeyboardLayout {
        to: KeyboardLayout,
    },
    /// Run a program: the first element is the program, the rest its arguments.
    Spawn {
        command: Vec<String>,
    },
    /// Let the focused window's keyboard shortcuts inhibitor go, or take
    /// effect again (a virtual machine or remote desktop that asked for
    /// every key). Its binding always reaches the window manager: it is the
    /// way out of such a window.
    ToggleKeyboardShortcutsInhibit,
}

/// The `action` names as they appear in the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum ActionName {
    CloseWindow,
    FocusLeft,
    FocusRight,
    FocusUp,
    FocusDown,
    MoveColumnLeft,
    MoveColumnRight,
    ToggleMode,
    SetMode,
    ToggleFloating,
    SwitchWorkspaceUp,
    SwitchWorkspaceDown,
    ConsumeIntoColumnLeft,
    ConsumeIntoColumnRight,
    ExpelFromColumn,
    GrowColumn,
    ShrinkColumn,
    MoveWindowToWorkspaceUp,
    MoveWindowToWorkspaceDown,
    FocusOutputLeft,
    FocusOutputRight,
    ToggleMaximize,
    ToggleFullscreen,
    MoveWindowToOutputLeft,
    MoveWindowToOutputRight,
    SwitcherNext,
    SwitcherPrevious,
    ToggleOverview,
    FocusWorkspace,
    Spawn,
    NextLayout,
    PreviousLayout,
    SetLayout,
    SwapLeft,
    SwapRight,
    SwapUp,
    SwapDown,
    IncreaseMasters,
    DecreaseMasters,
    RotateLayout,
    CycleColumnWidth,
    CycleColumnWidthBack,
    ToggleTabbedColumn,
    CentreColumn,
    MoveColumnToWorkspaceUp,
    MoveColumnToWorkspaceDown,
    MoveColumnToOutputLeft,
    MoveColumnToOutputRight,
    SnapLeft,
    SnapRight,
    SnapUp,
    SnapDown,
    ToggleAlwaysOnTop,
    ToggleOnAllWorkspaces,
    MoveWorkspaceToOutputLeft,
    MoveWorkspaceToOutputRight,
    FocusWorkspacePrevious,
    MoveToScratchpad,
    ToggleScratchpad,
    SwitchLayout,
    FocusColumnFirst,
    FocusColumnLast,
    FocusColumnRightOrFirst,
    FocusColumnLeftOrLast,
    FocusLeftOrOutput,
    FocusRightOrOutput,
    FocusUpOrOutput,
    FocusDownOrOutput,
    FocusUpOrWorkspace,
    FocusDownOrWorkspace,
    FocusDownOrLeft,
    FocusDownOrRight,
    FocusUpOrLeft,
    FocusUpOrRight,
    FocusDownOrTop,
    FocusUpOrBottom,
    FocusWindowTop,
    FocusWindowBottom,
    FocusWindowPrevious,
    FocusFloating,
    FocusTiling,
    SwitchFocusFloatingTiling,
    MoveWindowToFloating,
    MoveWindowToTiling,
    MoveColumnToFirst,
    MoveColumnToLast,
    MoveWindowUpOrToWorkspaceUp,
    MoveWindowDownOrToWorkspaceDown,
    MoveColumnLeftOrToOutputLeft,
    MoveColumnRightOrToOutputRight,
    ConsumeOrExpelLeft,
    ConsumeOrExpelRight,
    CentreVisibleColumns,
    ExpandColumnToAvailableWidth,
    ResetWindowHeight,
    MoveWorkspaceUp,
    MoveWorkspaceDown,
    FocusOutputUp,
    FocusOutputDown,
    FocusOutputNext,
    FocusOutputPrevious,
    MoveWindowToOutputUp,
    MoveWindowToOutputDown,
    MoveWindowToOutputNext,
    MoveWindowToOutputPrevious,
    MoveColumnToOutputUp,
    MoveColumnToOutputDown,
    MoveColumnToOutputNext,
    MoveColumnToOutputPrevious,
    MoveWorkspaceToOutputUp,
    MoveWorkspaceToOutputDown,
    MoveWorkspaceToOutputNext,
    MoveWorkspaceToOutputPrevious,
    FocusColumn,
    MoveColumnToIndex,
    MoveWindowToWorkspace,
    MoveColumnToWorkspace,
    MoveWorkspaceToIndex,
    FocusOutput,
    MoveWindowToOutput,
    MoveColumnToOutput,
    MoveWorkspaceToOutput,
    SetColumnWidth,
    SetWindowHeight,
    ToggleKeyboardShortcutsInhibit,
}

/// Which keyboard layout `switch-layout` switches to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KeyboardLayout {
    /// The next one; after the last, the first.
    #[default]
    Next,
    /// Layout N, counting from 0 in the keymap's order.
    Index(u32),
}

impl Serialize for KeyboardLayout {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            KeyboardLayout::Next => s.serialize_str("next"),
            KeyboardLayout::Index(n) => s.serialize_u32(*n),
        }
    }
}

impl<'de> Deserialize<'de> for KeyboardLayout {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl de::Visitor<'_> for V {
            type Value = KeyboardLayout;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("\"next\" or a keyboard layout's number from 0")
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<KeyboardLayout, E> {
                u32::try_from(v).map(KeyboardLayout::Index).map_err(|_| {
                    E::custom(format!(
                        "keyboard_layout is \"next\" or a layout's number from 0 (and must fit in 32 bits), found {v}"
                    ))
                })
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<KeyboardLayout, E> {
                self.visit_i64(i64::try_from(v).unwrap_or(i64::MAX))
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<KeyboardLayout, E> {
                match v {
                    "next" => Ok(KeyboardLayout::Next),
                    _ => Err(E::custom(format!(
                        "keyboard_layout is \"next\" or a layout's number from 0, found \"{v}\""
                    ))),
                }
            }
        }
        d.deserialize_any(V)
    }
}

/// A width or a height `set-column-width` and `set-window-height` set, in
/// whole percent: `"50%"` sets it (1 to 100), `"+10%"` and `"-10%"` change
/// it (-100 to 100, not 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SizeChange {
    Set(u8),
    Adjust(i8),
}

impl SizeChange {
    /// As a fraction: what it sets, or the change.
    pub fn fraction(self) -> f64 {
        match self {
            SizeChange::Set(p) => f64::from(p) / 100.0,
            SizeChange::Adjust(p) => f64::from(p) / 100.0,
        }
    }
}

impl FromStr for SizeChange {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        let wrong = || {
            format!("\"{s}\" is not a size: write \"50%\" to set it, \"+10%\" or \"-10%\" to change it (whole percent)")
        };
        let number = s.trim().strip_suffix('%').ok_or_else(wrong)?;
        let (sign, digits) = match number.as_bytes().first() {
            Some(b'+') => (1, &number[1..]),
            Some(b'-') => (-1, &number[1..]),
            _ => (0, number),
        };
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return Err(wrong());
        }
        let n: u32 = digits.parse().map_err(|_| wrong())?;
        match sign {
            0 if (1..=100).contains(&n) => Ok(SizeChange::Set(n as u8)),
            0 => Err(format!("\"{s}\": a size is 1% to 100%")),
            _ if (1..=100).contains(&n) => Ok(SizeChange::Adjust(sign * n as i8)),
            _ => Err(format!("\"{s}\": a change is 1% to 100% either way")),
        }
    }
}

impl fmt::Display for SizeChange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SizeChange::Set(p) => write!(f, "{p}%"),
            SizeChange::Adjust(p) => write!(f, "{p:+}%"),
        }
    }
}

impl Serialize for SizeChange {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for SizeChange {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?.parse().map_err(de::Error::custom)
    }
}

/// One entry of `[[bindings]]`.
///
/// The three switches have defaults that depend on the binding (see
/// [`Binding::new`]); a file that leaves them out gets those, and one written
/// back leaves out every switch that has its default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    pub chord: Chord,
    pub action: Action,
    /// Held down, the action runs again and again, at the keyboard's repeat
    /// delay and rate (`[input.keyboard]` of limen.toml), until the key is
    /// released.
    pub repeat: bool,
    /// The binding also works while the session is locked. Only `spawn` and
    /// `switch-layout` may have it: nothing may change the windows of a
    /// locked session.
    pub allow_when_locked: bool,
    /// A window that inhibits keyboard shortcuts (a virtual machine, a
    /// remote desktop) gets the chord instead of the window manager. False:
    /// the binding works whatever window has the keyboard.
    pub allow_inhibiting: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBinding {
    chord: Chord,
    action: ActionName,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    repeat: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    allow_when_locked: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    allow_inhibiting: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    command: Option<Vec<String>>,
    /// Only for `focus-workspace`, `move-window-to-workspace` and
    /// `move-column-to-workspace`: a number, counting from 1, or the name of
    /// a workspace; for `move-workspace-to-index` a number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    workspace: Option<WorkspaceRef>,
    /// Only for `focus-column` and `move-column-to-index`: from 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    column: Option<u32>,
    /// Only for `focus-output` and `move-window-`, `move-column-` and
    /// `move-workspace-to-output`: a connector name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    output: Option<String>,
    /// Only for `set-column-width`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    width: Option<SizeChange>,
    /// Only for `set-window-height`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    height: Option<SizeChange>,
    /// Only for `set-layout`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    layout: Option<LayoutKind>,
    /// Only for `set-mode`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mode: Option<Mode>,
    /// Only for `switch-layout`: `"next"` (also when left out) or a number
    /// from 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    keyboard_layout: Option<KeyboardLayout>,
}

/// The `workspace` of `focus-workspace`: `2` or `"web"`.
pub(crate) enum WorkspaceRef {
    Number(u32),
    Name(String),
}

impl Serialize for WorkspaceRef {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            WorkspaceRef::Number(n) => s.serialize_u32(*n),
            WorkspaceRef::Name(name) => s.serialize_str(name),
        }
    }
}

impl<'de> Deserialize<'de> for WorkspaceRef {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl de::Visitor<'_> for V {
            type Value = WorkspaceRef;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a workspace number from 1 or a workspace name")
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<WorkspaceRef, E> {
                match u32::try_from(v) {
                    Ok(n) if n >= 1 => Ok(WorkspaceRef::Number(n)),
                    _ => Err(E::custom(format!(
                        "workspace counts from 1 (and must fit in 32 bits), found {v}"
                    ))),
                }
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<WorkspaceRef, E> {
                self.visit_i64(i64::try_from(v).unwrap_or(i64::MAX))
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<WorkspaceRef, E> {
                if v.trim().is_empty() {
                    return Err(E::custom("workspace must not be empty"));
                }
                super::workspaces::check_name(v).map_err(E::custom)?;
                Ok(WorkspaceRef::Name(v.to_owned()))
            }
        }
        d.deserialize_any(V)
    }
}

/// The fields that name an action and its arguments, as `[[bindings]]` and
/// `[[hot_corners.corner]]` write them.
pub(crate) struct RawAction {
    pub(crate) action: ActionName,
    pub(crate) command: Option<Vec<String>>,
    pub(crate) workspace: Option<WorkspaceRef>,
    pub(crate) column: Option<u32>,
    pub(crate) output: Option<String>,
    pub(crate) width: Option<SizeChange>,
    pub(crate) height: Option<SizeChange>,
    pub(crate) layout: Option<LayoutKind>,
    pub(crate) mode: Option<Mode>,
    pub(crate) keyboard_layout: Option<KeyboardLayout>,
}

/// The action the fields name, or why they name none; `label` begins each
/// message (`binding "Super+Q"`, `corner "top-left"`). The bindings' parser,
/// shared by every place that runs an action from the file.
pub(crate) fn action_of(label: &str, r: RawAction) -> Result<Action, String> {
    use ActionName as N;
    if r.command.is_some() && r.action != N::Spawn {
        return Err(format!("{label}: only action \"spawn\" takes a command"));
    }
    let takes_workspace = matches!(
        r.action,
        N::FocusWorkspace | N::MoveWindowToWorkspace | N::MoveColumnToWorkspace | N::MoveWorkspaceToIndex
    );
    if r.workspace.is_some() && !takes_workspace {
        return Err(format!(
            "{label}: only action \"focus-workspace\" takes a workspace, and \"move-window-to-workspace\", \"move-column-to-workspace\" and \"move-workspace-to-index\""
        ));
    }
    if r.column.is_some() && !matches!(r.action, N::FocusColumn | N::MoveColumnToIndex) {
        return Err(format!(
            "{label}: only actions \"focus-column\" and \"move-column-to-index\" take a column"
        ));
    }
    let takes_output = matches!(
        r.action,
        N::FocusOutput | N::MoveWindowToOutput | N::MoveColumnToOutput | N::MoveWorkspaceToOutput
    );
    if r.output.is_some() && !takes_output {
        return Err(format!(
            "{label}: only actions \"focus-output\", \"move-window-to-output\", \"move-column-to-output\" and \"move-workspace-to-output\" take an output"
        ));
    }
    if r.width.is_some() && r.action != N::SetColumnWidth {
        return Err(format!("{label}: only action \"set-column-width\" takes a width"));
    }
    if r.height.is_some() && r.action != N::SetWindowHeight {
        return Err(format!("{label}: only action \"set-window-height\" takes a height"));
    }
    let column = |action: &str| match r.column {
        Some(c) if c >= 1 => Ok(c),
        Some(_) => Err(format!("{label}: column counts from 1")),
        None => Err(format!(
            "{label}: action \"{action}\" needs column = N (counting from 1)"
        )),
    };
    let output = |action: &str| match r.output.as_deref().map(str::trim) {
        Some(o) if !o.is_empty() => Ok(o.to_owned()),
        Some(_) => Err(format!("{label}: output must not be empty")),
        None => Err(format!(
            "{label}: action \"{action}\" needs output = \"NAME\" (a connector name, such as \"DP-1\")"
        )),
    };
    let workspace_needed = |action: &str| {
        format!("{label}: action \"{action}\" needs workspace = N (counting from 1) or workspace = \"name\"")
    };
    if r.layout.is_some() && r.action != N::SetLayout {
        return Err(format!("{label}: only action \"set-layout\" takes a layout"));
    }
    if r.mode.is_some() && r.action != N::SetMode {
        return Err(format!("{label}: only action \"set-mode\" takes a mode"));
    }
    if r.keyboard_layout.is_some() && r.action != N::SwitchLayout {
        return Err(format!(
            "{label}: only action \"switch-layout\" takes a keyboard_layout"
        ));
    }
    let action = match (r.action, r.command) {
        (N::Spawn, Some(command)) if !command.is_empty() && !command[0].is_empty() => Action::Spawn { command },
        (N::Spawn, _) => {
            return Err(format!(
                "{label}: action \"spawn\" needs a non-empty command = [\"program\", \"arg\", ...]"
            ));
        }
        (N::FocusWorkspace, _) => match r.workspace {
            Some(WorkspaceRef::Number(workspace)) => Action::FocusWorkspace { workspace },
            Some(WorkspaceRef::Name(name)) => Action::FocusWorkspaceNamed { name },
            None => {
                return Err(format!(
                    "{label}: action \"focus-workspace\" needs workspace = N (counting from 1) or workspace = \"name\""
                ));
            }
        },
        (N::SetLayout, _) => match r.layout {
            Some(layout) => Action::SetLayout { layout },
            None => {
                let known: Vec<&str> = LayoutKind::ALL.iter().map(|k| k.name()).collect();
                return Err(format!(
                    "{label}: action \"set-layout\" needs layout = \"name\" (one of {})",
                    known.join(", ")
                ));
            }
        },
        (N::SetMode, _) => match r.mode {
            Some(mode) => Action::SetMode { mode },
            None => {
                return Err(format!(
                    "{label}: action \"set-mode\" needs mode = \"scrolling\", \"tiling\" or \"stacking\""
                ));
            }
        },
        (N::SwitchLayout, _) => Action::SwitchKeyboardLayout {
            to: r.keyboard_layout.unwrap_or_default(),
        },
        (N::FocusColumn, _) => Action::FocusColumn {
            column: column("focus-column")?,
        },
        (N::MoveColumnToIndex, _) => Action::MoveColumnToIndex {
            column: column("move-column-to-index")?,
        },
        (N::MoveWindowToWorkspace, _) => match r.workspace {
            Some(WorkspaceRef::Number(workspace)) => Action::MoveWindowToWorkspace { workspace },
            Some(WorkspaceRef::Name(name)) => Action::MoveWindowToWorkspaceNamed { name },
            None => return Err(workspace_needed("move-window-to-workspace")),
        },
        (N::MoveColumnToWorkspace, _) => match r.workspace {
            Some(WorkspaceRef::Number(workspace)) => Action::MoveColumnToWorkspace { workspace },
            Some(WorkspaceRef::Name(name)) => Action::MoveColumnToWorkspaceNamed { name },
            None => return Err(workspace_needed("move-column-to-workspace")),
        },
        (N::MoveWorkspaceToIndex, _) => match r.workspace {
            Some(WorkspaceRef::Number(workspace)) => Action::MoveWorkspaceToIndex { workspace },
            Some(WorkspaceRef::Name(_)) => {
                return Err(format!(
                    "{label}: move-workspace-to-index takes a place, workspace = N (counting from 1), not a name"
                ));
            }
            None => {
                return Err(format!(
                    "{label}: action \"move-workspace-to-index\" needs workspace = N (counting from 1)"
                ));
            }
        },
        (N::FocusOutput, _) => Action::FocusOutputNamed {
            output: output("focus-output")?,
        },
        (N::MoveWindowToOutput, _) => Action::MoveWindowToOutputNamed {
            output: output("move-window-to-output")?,
        },
        (N::MoveColumnToOutput, _) => Action::MoveColumnToOutputNamed {
            output: output("move-column-to-output")?,
        },
        (N::MoveWorkspaceToOutput, _) => Action::MoveWorkspaceToOutputNamed {
            output: output("move-workspace-to-output")?,
        },
        (N::SetColumnWidth, _) => match r.width {
            Some(width) => Action::SetColumnWidth { width },
            None => {
                return Err(format!(
                    "{label}: action \"set-column-width\" needs width = \"50%\", \"+10%\" or \"-10%\""
                ));
            }
        },
        (N::SetWindowHeight, _) => match r.height {
            Some(height) => Action::SetWindowHeight { height },
            None => {
                return Err(format!(
                    "{label}: action \"set-window-height\" needs height = \"50%\", \"+10%\" or \"-10%\""
                ));
            }
        },
        (_, Some(_)) => unreachable!("checked above"),
        (N::CloseWindow, None) => Action::CloseWindow,
        (N::FocusLeft, None) => Action::FocusLeft,
        (N::FocusRight, None) => Action::FocusRight,
        (N::FocusUp, None) => Action::FocusUp,
        (N::FocusDown, None) => Action::FocusDown,
        (N::MoveColumnLeft, None) => Action::MoveColumnLeft,
        (N::MoveColumnRight, None) => Action::MoveColumnRight,
        (N::ToggleMode, None) => Action::ToggleMode,
        (N::ToggleFloating, None) => Action::ToggleFloating,
        (N::SwitchWorkspaceUp, None) => Action::SwitchWorkspaceUp,
        (N::SwitchWorkspaceDown, None) => Action::SwitchWorkspaceDown,
        (N::ConsumeIntoColumnLeft, None) => Action::ConsumeIntoColumnLeft,
        (N::ConsumeIntoColumnRight, None) => Action::ConsumeIntoColumnRight,
        (N::ExpelFromColumn, None) => Action::ExpelFromColumn,
        (N::GrowColumn, None) => Action::GrowColumn,
        (N::ShrinkColumn, None) => Action::ShrinkColumn,
        (N::MoveWindowToWorkspaceUp, None) => Action::MoveWindowToWorkspaceUp,
        (N::MoveWindowToWorkspaceDown, None) => Action::MoveWindowToWorkspaceDown,
        (N::FocusOutputLeft, None) => Action::FocusOutputLeft,
        (N::FocusOutputRight, None) => Action::FocusOutputRight,
        (N::ToggleMaximize, None) => Action::ToggleMaximize,
        (N::ToggleFullscreen, None) => Action::ToggleFullscreen,
        (N::MoveWindowToOutputLeft, None) => Action::MoveWindowToOutputLeft,
        (N::MoveWindowToOutputRight, None) => Action::MoveWindowToOutputRight,
        (N::SwitcherNext, None) => Action::SwitcherNext,
        (N::SwitcherPrevious, None) => Action::SwitcherPrevious,
        (N::ToggleOverview, None) => Action::ToggleOverview,
        (N::NextLayout, None) => Action::NextLayout,
        (N::PreviousLayout, None) => Action::PreviousLayout,
        (N::SwapLeft, None) => Action::SwapLeft,
        (N::SwapRight, None) => Action::SwapRight,
        (N::SwapUp, None) => Action::SwapUp,
        (N::SwapDown, None) => Action::SwapDown,
        (N::IncreaseMasters, None) => Action::IncreaseMasters,
        (N::DecreaseMasters, None) => Action::DecreaseMasters,
        (N::RotateLayout, None) => Action::RotateLayout,
        (N::CycleColumnWidth, None) => Action::CycleColumnWidth,
        (N::CycleColumnWidthBack, None) => Action::CycleColumnWidthBack,
        (N::ToggleTabbedColumn, None) => Action::ToggleTabbedColumn,
        (N::CentreColumn, None) => Action::CentreColumn,
        (N::MoveColumnToWorkspaceUp, None) => Action::MoveColumnToWorkspaceUp,
        (N::MoveColumnToWorkspaceDown, None) => Action::MoveColumnToWorkspaceDown,
        (N::MoveColumnToOutputLeft, None) => Action::MoveColumnToOutputLeft,
        (N::MoveColumnToOutputRight, None) => Action::MoveColumnToOutputRight,
        (N::SnapLeft, None) => Action::SnapLeft,
        (N::SnapRight, None) => Action::SnapRight,
        (N::SnapUp, None) => Action::SnapUp,
        (N::SnapDown, None) => Action::SnapDown,
        (N::ToggleAlwaysOnTop, None) => Action::ToggleAlwaysOnTop,
        (N::ToggleOnAllWorkspaces, None) => Action::ToggleOnAllWorkspaces,
        (N::MoveWorkspaceToOutputLeft, None) => Action::MoveWorkspaceToOutputLeft,
        (N::MoveWorkspaceToOutputRight, None) => Action::MoveWorkspaceToOutputRight,
        (N::FocusWorkspacePrevious, None) => Action::FocusWorkspacePrevious,
        (N::MoveToScratchpad, None) => Action::MoveToScratchpad,
        (N::ToggleScratchpad, None) => Action::ToggleScratchpad,
        (N::FocusColumnFirst, None) => Action::FocusColumnFirst,
        (N::FocusColumnLast, None) => Action::FocusColumnLast,
        (N::FocusColumnRightOrFirst, None) => Action::FocusColumnRightOrFirst,
        (N::FocusColumnLeftOrLast, None) => Action::FocusColumnLeftOrLast,
        (N::FocusLeftOrOutput, None) => Action::FocusLeftOrOutput,
        (N::FocusRightOrOutput, None) => Action::FocusRightOrOutput,
        (N::FocusUpOrOutput, None) => Action::FocusUpOrOutput,
        (N::FocusDownOrOutput, None) => Action::FocusDownOrOutput,
        (N::FocusUpOrWorkspace, None) => Action::FocusUpOrWorkspace,
        (N::FocusDownOrWorkspace, None) => Action::FocusDownOrWorkspace,
        (N::FocusDownOrLeft, None) => Action::FocusDownOrLeft,
        (N::FocusDownOrRight, None) => Action::FocusDownOrRight,
        (N::FocusUpOrLeft, None) => Action::FocusUpOrLeft,
        (N::FocusUpOrRight, None) => Action::FocusUpOrRight,
        (N::FocusDownOrTop, None) => Action::FocusDownOrTop,
        (N::FocusUpOrBottom, None) => Action::FocusUpOrBottom,
        (N::FocusWindowTop, None) => Action::FocusWindowTop,
        (N::FocusWindowBottom, None) => Action::FocusWindowBottom,
        (N::FocusWindowPrevious, None) => Action::FocusWindowPrevious,
        (N::FocusFloating, None) => Action::FocusFloating,
        (N::FocusTiling, None) => Action::FocusTiling,
        (N::SwitchFocusFloatingTiling, None) => Action::SwitchFocusFloatingTiling,
        (N::MoveWindowToFloating, None) => Action::MoveWindowToFloating,
        (N::MoveWindowToTiling, None) => Action::MoveWindowToTiling,
        (N::MoveColumnToFirst, None) => Action::MoveColumnToFirst,
        (N::MoveColumnToLast, None) => Action::MoveColumnToLast,
        (N::MoveWindowUpOrToWorkspaceUp, None) => Action::MoveWindowUpOrToWorkspaceUp,
        (N::MoveWindowDownOrToWorkspaceDown, None) => Action::MoveWindowDownOrToWorkspaceDown,
        (N::MoveColumnLeftOrToOutputLeft, None) => Action::MoveColumnLeftOrToOutputLeft,
        (N::MoveColumnRightOrToOutputRight, None) => Action::MoveColumnRightOrToOutputRight,
        (N::ConsumeOrExpelLeft, None) => Action::ConsumeOrExpelLeft,
        (N::ConsumeOrExpelRight, None) => Action::ConsumeOrExpelRight,
        (N::CentreVisibleColumns, None) => Action::CentreVisibleColumns,
        (N::ExpandColumnToAvailableWidth, None) => Action::ExpandColumnToAvailableWidth,
        (N::ResetWindowHeight, None) => Action::ResetWindowHeight,
        (N::MoveWorkspaceUp, None) => Action::MoveWorkspaceUp,
        (N::MoveWorkspaceDown, None) => Action::MoveWorkspaceDown,
        (N::FocusOutputUp, None) => Action::FocusOutputUp,
        (N::FocusOutputDown, None) => Action::FocusOutputDown,
        (N::FocusOutputNext, None) => Action::FocusOutputNext,
        (N::FocusOutputPrevious, None) => Action::FocusOutputPrevious,
        (N::MoveWindowToOutputUp, None) => Action::MoveWindowToOutputUp,
        (N::MoveWindowToOutputDown, None) => Action::MoveWindowToOutputDown,
        (N::MoveWindowToOutputNext, None) => Action::MoveWindowToOutputNext,
        (N::MoveWindowToOutputPrevious, None) => Action::MoveWindowToOutputPrevious,
        (N::MoveColumnToOutputUp, None) => Action::MoveColumnToOutputUp,
        (N::MoveColumnToOutputDown, None) => Action::MoveColumnToOutputDown,
        (N::MoveColumnToOutputNext, None) => Action::MoveColumnToOutputNext,
        (N::MoveColumnToOutputPrevious, None) => Action::MoveColumnToOutputPrevious,
        (N::MoveWorkspaceToOutputUp, None) => Action::MoveWorkspaceToOutputUp,
        (N::MoveWorkspaceToOutputDown, None) => Action::MoveWorkspaceToOutputDown,
        (N::MoveWorkspaceToOutputNext, None) => Action::MoveWorkspaceToOutputNext,
        (N::MoveWorkspaceToOutputPrevious, None) => Action::MoveWorkspaceToOutputPrevious,
        (N::ToggleKeyboardShortcutsInhibit, None) => Action::ToggleKeyboardShortcutsInhibit,
    };
    Ok(action)
}

impl TryFrom<RawBinding> for Binding {
    type Error = String;
    fn try_from(r: RawBinding) -> Result<Self, String> {
        let chord = r.chord;
        let action = action_of(
            &format!("binding \"{chord}\""),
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
        if r.allow_when_locked == Some(true) && !Binding::may_work_when_locked(&action) {
            return Err(format!(
                "binding \"{chord}\": allow_when_locked is only for \"spawn\" and \"switch-layout\" bindings (nothing may change the windows of a locked session)"
            ));
        }
        if r.allow_inhibiting == Some(true) && action == Action::ToggleKeyboardShortcutsInhibit {
            return Err(format!(
                "binding \"{chord}\": toggle-keyboard-shortcuts-inhibit cannot have allow_inhibiting = true (it is the way out of a window that inhibits shortcuts)"
            ));
        }
        let mut binding = Binding::new(chord, action);
        binding.repeat = r.repeat.unwrap_or(binding.repeat);
        binding.allow_when_locked = r.allow_when_locked.unwrap_or(binding.allow_when_locked);
        binding.allow_inhibiting = r.allow_inhibiting.unwrap_or(binding.allow_inhibiting);
        Ok(binding)
    }
}

/// The fields that name `action` and its arguments, as the file writes them.
pub(crate) fn raw_action(action: &Action) -> RawAction {
    use ActionName as N;
    let (mut keyboard_layout, mut mode) = (None, None);
    let (mut column, mut output, mut width, mut height) = (None, None, None, None);
    let (action, command, workspace, layout) = match action {
        Action::CloseWindow => (N::CloseWindow, None, None, None),
        Action::FocusLeft => (N::FocusLeft, None, None, None),
        Action::FocusRight => (N::FocusRight, None, None, None),
        Action::FocusUp => (N::FocusUp, None, None, None),
        Action::FocusDown => (N::FocusDown, None, None, None),
        Action::MoveColumnLeft => (N::MoveColumnLeft, None, None, None),
        Action::MoveColumnRight => (N::MoveColumnRight, None, None, None),
        Action::ToggleMode => (N::ToggleMode, None, None, None),
        Action::SetMode { mode: m } => {
            mode = Some(*m);
            (N::SetMode, None, None, None)
        }
        Action::ToggleFloating => (N::ToggleFloating, None, None, None),
        Action::SwitchWorkspaceUp => (N::SwitchWorkspaceUp, None, None, None),
        Action::SwitchWorkspaceDown => (N::SwitchWorkspaceDown, None, None, None),
        Action::ConsumeIntoColumnLeft => (N::ConsumeIntoColumnLeft, None, None, None),
        Action::ConsumeIntoColumnRight => (N::ConsumeIntoColumnRight, None, None, None),
        Action::ExpelFromColumn => (N::ExpelFromColumn, None, None, None),
        Action::GrowColumn => (N::GrowColumn, None, None, None),
        Action::ShrinkColumn => (N::ShrinkColumn, None, None, None),
        Action::MoveWindowToWorkspaceUp => (N::MoveWindowToWorkspaceUp, None, None, None),
        Action::MoveWindowToWorkspaceDown => (N::MoveWindowToWorkspaceDown, None, None, None),
        Action::FocusOutputLeft => (N::FocusOutputLeft, None, None, None),
        Action::FocusOutputRight => (N::FocusOutputRight, None, None, None),
        Action::ToggleMaximize => (N::ToggleMaximize, None, None, None),
        Action::ToggleFullscreen => (N::ToggleFullscreen, None, None, None),
        Action::MoveWindowToOutputLeft => (N::MoveWindowToOutputLeft, None, None, None),
        Action::MoveWindowToOutputRight => (N::MoveWindowToOutputRight, None, None, None),
        Action::SwitcherNext => (N::SwitcherNext, None, None, None),
        Action::SwitcherPrevious => (N::SwitcherPrevious, None, None, None),
        Action::ToggleOverview => (N::ToggleOverview, None, None, None),
        Action::NextLayout => (N::NextLayout, None, None, None),
        Action::PreviousLayout => (N::PreviousLayout, None, None, None),
        Action::SwapLeft => (N::SwapLeft, None, None, None),
        Action::SwapRight => (N::SwapRight, None, None, None),
        Action::SwapUp => (N::SwapUp, None, None, None),
        Action::SwapDown => (N::SwapDown, None, None, None),
        Action::IncreaseMasters => (N::IncreaseMasters, None, None, None),
        Action::DecreaseMasters => (N::DecreaseMasters, None, None, None),
        Action::RotateLayout => (N::RotateLayout, None, None, None),
        Action::CycleColumnWidth => (N::CycleColumnWidth, None, None, None),
        Action::CycleColumnWidthBack => (N::CycleColumnWidthBack, None, None, None),
        Action::ToggleTabbedColumn => (N::ToggleTabbedColumn, None, None, None),
        Action::CentreColumn => (N::CentreColumn, None, None, None),
        Action::MoveColumnToWorkspaceUp => (N::MoveColumnToWorkspaceUp, None, None, None),
        Action::MoveColumnToWorkspaceDown => (N::MoveColumnToWorkspaceDown, None, None, None),
        Action::MoveColumnToOutputLeft => (N::MoveColumnToOutputLeft, None, None, None),
        Action::MoveColumnToOutputRight => (N::MoveColumnToOutputRight, None, None, None),
        Action::SnapLeft => (N::SnapLeft, None, None, None),
        Action::SnapRight => (N::SnapRight, None, None, None),
        Action::SnapUp => (N::SnapUp, None, None, None),
        Action::SnapDown => (N::SnapDown, None, None, None),
        Action::ToggleAlwaysOnTop => (N::ToggleAlwaysOnTop, None, None, None),
        Action::ToggleOnAllWorkspaces => (N::ToggleOnAllWorkspaces, None, None, None),
        Action::MoveWorkspaceToOutputLeft => (N::MoveWorkspaceToOutputLeft, None, None, None),
        Action::MoveWorkspaceToOutputRight => (N::MoveWorkspaceToOutputRight, None, None, None),
        Action::FocusWorkspacePrevious => (N::FocusWorkspacePrevious, None, None, None),
        Action::MoveToScratchpad => (N::MoveToScratchpad, None, None, None),
        Action::ToggleScratchpad => (N::ToggleScratchpad, None, None, None),
        Action::FocusColumnFirst => (N::FocusColumnFirst, None, None, None),
        Action::FocusColumnLast => (N::FocusColumnLast, None, None, None),
        Action::FocusColumnRightOrFirst => (N::FocusColumnRightOrFirst, None, None, None),
        Action::FocusColumnLeftOrLast => (N::FocusColumnLeftOrLast, None, None, None),
        Action::FocusLeftOrOutput => (N::FocusLeftOrOutput, None, None, None),
        Action::FocusRightOrOutput => (N::FocusRightOrOutput, None, None, None),
        Action::FocusUpOrOutput => (N::FocusUpOrOutput, None, None, None),
        Action::FocusDownOrOutput => (N::FocusDownOrOutput, None, None, None),
        Action::FocusUpOrWorkspace => (N::FocusUpOrWorkspace, None, None, None),
        Action::FocusDownOrWorkspace => (N::FocusDownOrWorkspace, None, None, None),
        Action::FocusDownOrLeft => (N::FocusDownOrLeft, None, None, None),
        Action::FocusDownOrRight => (N::FocusDownOrRight, None, None, None),
        Action::FocusUpOrLeft => (N::FocusUpOrLeft, None, None, None),
        Action::FocusUpOrRight => (N::FocusUpOrRight, None, None, None),
        Action::FocusDownOrTop => (N::FocusDownOrTop, None, None, None),
        Action::FocusUpOrBottom => (N::FocusUpOrBottom, None, None, None),
        Action::FocusWindowTop => (N::FocusWindowTop, None, None, None),
        Action::FocusWindowBottom => (N::FocusWindowBottom, None, None, None),
        Action::FocusWindowPrevious => (N::FocusWindowPrevious, None, None, None),
        Action::FocusFloating => (N::FocusFloating, None, None, None),
        Action::FocusTiling => (N::FocusTiling, None, None, None),
        Action::SwitchFocusFloatingTiling => (N::SwitchFocusFloatingTiling, None, None, None),
        Action::MoveWindowToFloating => (N::MoveWindowToFloating, None, None, None),
        Action::MoveWindowToTiling => (N::MoveWindowToTiling, None, None, None),
        Action::MoveColumnToFirst => (N::MoveColumnToFirst, None, None, None),
        Action::MoveColumnToLast => (N::MoveColumnToLast, None, None, None),
        Action::MoveWindowUpOrToWorkspaceUp => (N::MoveWindowUpOrToWorkspaceUp, None, None, None),
        Action::MoveWindowDownOrToWorkspaceDown => (N::MoveWindowDownOrToWorkspaceDown, None, None, None),
        Action::MoveColumnLeftOrToOutputLeft => (N::MoveColumnLeftOrToOutputLeft, None, None, None),
        Action::MoveColumnRightOrToOutputRight => (N::MoveColumnRightOrToOutputRight, None, None, None),
        Action::ConsumeOrExpelLeft => (N::ConsumeOrExpelLeft, None, None, None),
        Action::ConsumeOrExpelRight => (N::ConsumeOrExpelRight, None, None, None),
        Action::CentreVisibleColumns => (N::CentreVisibleColumns, None, None, None),
        Action::ExpandColumnToAvailableWidth => (N::ExpandColumnToAvailableWidth, None, None, None),
        Action::ResetWindowHeight => (N::ResetWindowHeight, None, None, None),
        Action::MoveWorkspaceUp => (N::MoveWorkspaceUp, None, None, None),
        Action::MoveWorkspaceDown => (N::MoveWorkspaceDown, None, None, None),
        Action::FocusOutputUp => (N::FocusOutputUp, None, None, None),
        Action::FocusOutputDown => (N::FocusOutputDown, None, None, None),
        Action::FocusOutputNext => (N::FocusOutputNext, None, None, None),
        Action::FocusOutputPrevious => (N::FocusOutputPrevious, None, None, None),
        Action::MoveWindowToOutputUp => (N::MoveWindowToOutputUp, None, None, None),
        Action::MoveWindowToOutputDown => (N::MoveWindowToOutputDown, None, None, None),
        Action::MoveWindowToOutputNext => (N::MoveWindowToOutputNext, None, None, None),
        Action::MoveWindowToOutputPrevious => (N::MoveWindowToOutputPrevious, None, None, None),
        Action::MoveColumnToOutputUp => (N::MoveColumnToOutputUp, None, None, None),
        Action::MoveColumnToOutputDown => (N::MoveColumnToOutputDown, None, None, None),
        Action::MoveColumnToOutputNext => (N::MoveColumnToOutputNext, None, None, None),
        Action::MoveColumnToOutputPrevious => (N::MoveColumnToOutputPrevious, None, None, None),
        Action::MoveWorkspaceToOutputUp => (N::MoveWorkspaceToOutputUp, None, None, None),
        Action::MoveWorkspaceToOutputDown => (N::MoveWorkspaceToOutputDown, None, None, None),
        Action::MoveWorkspaceToOutputNext => (N::MoveWorkspaceToOutputNext, None, None, None),
        Action::MoveWorkspaceToOutputPrevious => (N::MoveWorkspaceToOutputPrevious, None, None, None),
        Action::FocusWorkspace { workspace } => (N::FocusWorkspace, None, Some(WorkspaceRef::Number(*workspace)), None),
        Action::FocusWorkspaceNamed { name } => (N::FocusWorkspace, None, Some(WorkspaceRef::Name(name.clone())), None),
        Action::SetLayout { layout } => (N::SetLayout, None, None, Some(*layout)),
        Action::SwitchKeyboardLayout { to } => {
            // `next` is what a binding without the key means.
            keyboard_layout = Some(*to).filter(|to| *to != KeyboardLayout::Next);
            (N::SwitchLayout, None, None, None)
        }
        Action::Spawn { command } => (N::Spawn, Some(command.clone()), None, None),
        Action::FocusColumn { column: c } => {
            column = Some(*c);
            (N::FocusColumn, None, None, None)
        }
        Action::MoveColumnToIndex { column: c } => {
            column = Some(*c);
            (N::MoveColumnToIndex, None, None, None)
        }
        Action::MoveWindowToWorkspace { workspace } => (
            N::MoveWindowToWorkspace,
            None,
            Some(WorkspaceRef::Number(*workspace)),
            None,
        ),
        Action::MoveWindowToWorkspaceNamed { name } => (
            N::MoveWindowToWorkspace,
            None,
            Some(WorkspaceRef::Name(name.clone())),
            None,
        ),
        Action::MoveColumnToWorkspace { workspace } => (
            N::MoveColumnToWorkspace,
            None,
            Some(WorkspaceRef::Number(*workspace)),
            None,
        ),
        Action::MoveColumnToWorkspaceNamed { name } => (
            N::MoveColumnToWorkspace,
            None,
            Some(WorkspaceRef::Name(name.clone())),
            None,
        ),
        Action::MoveWorkspaceToIndex { workspace } => (
            N::MoveWorkspaceToIndex,
            None,
            Some(WorkspaceRef::Number(*workspace)),
            None,
        ),
        Action::FocusOutputNamed { output: o } => {
            output = Some(o.clone());
            (N::FocusOutput, None, None, None)
        }
        Action::MoveWindowToOutputNamed { output: o } => {
            output = Some(o.clone());
            (N::MoveWindowToOutput, None, None, None)
        }
        Action::MoveColumnToOutputNamed { output: o } => {
            output = Some(o.clone());
            (N::MoveColumnToOutput, None, None, None)
        }
        Action::MoveWorkspaceToOutputNamed { output: o } => {
            output = Some(o.clone());
            (N::MoveWorkspaceToOutput, None, None, None)
        }
        Action::SetColumnWidth { width: w } => {
            width = Some(*w);
            (N::SetColumnWidth, None, None, None)
        }
        Action::SetWindowHeight { height: h } => {
            height = Some(*h);
            (N::SetWindowHeight, None, None, None)
        }
        Action::ToggleKeyboardShortcutsInhibit => (N::ToggleKeyboardShortcutsInhibit, None, None, None),
    };
    RawAction {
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
    }
}

impl From<&Binding> for RawBinding {
    fn from(b: &Binding) -> Self {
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
        } = raw_action(&b.action);
        // Only the switches that differ from the binding's defaults.
        let defaults = Binding::new(b.chord.clone(), b.action.clone());
        let differs = |value: bool, default: bool| (value != default).then_some(value);
        RawBinding {
            chord: b.chord.clone(),
            action,
            repeat: differs(b.repeat, defaults.repeat),
            allow_when_locked: differs(b.allow_when_locked, defaults.allow_when_locked),
            allow_inhibiting: differs(b.allow_inhibiting, defaults.allow_inhibiting),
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

impl<'de> Deserialize<'de> for Binding {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        RawBinding::deserialize(d)?.try_into().map_err(de::Error::custom)
    }
}

impl Serialize for Binding {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        RawBinding::from(self).serialize(s)
    }
}

/// The keys that are held to change something step by step: their bindings
/// repeat whatever they run.
const REPEATING_KEYS: [&str; 4] = [
    "XF86AudioRaiseVolume",
    "XF86AudioLowerVolume",
    "XF86MonBrightnessUp",
    "XF86MonBrightnessDown",
];

/// The verbs of `playerctl` that only steer the media player.
const PLAYERCTL_VERBS: [&str; 6] = ["play-pause", "play", "pause", "stop", "next", "previous"];

impl Binding {
    /// A binding of `chord` to `action`, with the switches' defaults:
    ///
    /// - `repeat`: true for the keys held to change something step by step
    ///   (the volume and backlight keys, and the shell's volume and
    ///   brightness steps on any chord) and for the actions that move or
    ///   resize by one step (focus and move in a direction, also the
    ///   strip's `-or-` forms that go on to an output or a workspace at the
    ///   end, swap, the workspace above or below, a workspace moved up or
    ///   down, grow and shrink a column, a width or height changed by
    ///   `+N%` or `-N%`, one master more or fewer); false for everything else: toggles, closing, starting
    ///   programs, layouts, snapping.
    /// - `allow_when_locked`: true only for `switch-layout` and for the
    ///   programs that only change the sound, the backlight or the media
    ///   player: the shell's `victi-shell msg osd` volume, microphone and
    ///   brightness orders, and `playerctl` with one of play-pause, play,
    ///   pause, stop, next, previous. Any other program needs it written.
    /// - `allow_inhibiting`: false for the lock (`victi-lock`), the session
    ///   menu (`victi-shell msg session`) and
    ///   `toggle-keyboard-shortcuts-inhibit`; true for everything else, so a
    ///   virtual machine or a remote desktop gets its own Super chords.
    pub fn new(chord: Chord, action: Action) -> Binding {
        let repeat = Binding::default_repeat(&chord, &action);
        let allow_when_locked = Binding::default_allow_when_locked(&action);
        let allow_inhibiting = Binding::default_allow_inhibiting(&action);
        Binding {
            chord,
            action,
            repeat,
            allow_when_locked,
            allow_inhibiting,
        }
    }

    /// The default of `repeat` (see [`Binding::new`]).
    pub fn default_repeat(chord: &Chord, action: &Action) -> bool {
        use Action::*;
        if REPEATING_KEYS.contains(&chord.key.as_str()) {
            return true;
        }
        match action {
            FocusLeft
            | FocusRight
            | FocusUp
            | FocusDown
            | MoveColumnLeft
            | MoveColumnRight
            | SwapLeft
            | SwapRight
            | SwapUp
            | SwapDown
            | SwitchWorkspaceUp
            | SwitchWorkspaceDown
            | MoveWindowToWorkspaceUp
            | MoveWindowToWorkspaceDown
            | MoveColumnToWorkspaceUp
            | MoveColumnToWorkspaceDown
            | GrowColumn
            | ShrinkColumn
            | IncreaseMasters
            | DecreaseMasters
            // The strip's verbs that are one of these steps with a way on
            // at the end: a step too.
            | FocusColumnRightOrFirst
            | FocusColumnLeftOrLast
            | FocusLeftOrOutput
            | FocusRightOrOutput
            | FocusUpOrOutput
            | FocusDownOrOutput
            | FocusUpOrWorkspace
            | FocusDownOrWorkspace
            | FocusDownOrLeft
            | FocusDownOrRight
            | FocusUpOrLeft
            | FocusUpOrRight
            | FocusDownOrTop
            | FocusUpOrBottom
            | MoveWindowUpOrToWorkspaceUp
            | MoveWindowDownOrToWorkspaceDown
            | MoveColumnLeftOrToOutputLeft
            | MoveColumnRightOrToOutputRight
            | MoveWorkspaceUp
            | MoveWorkspaceDown => true,
            // A change by so much (grow-column and shrink-column are
            // +10% and -10%), not a size to set.
            SetColumnWidth {
                width: SizeChange::Adjust(_),
            }
            | SetWindowHeight {
                height: SizeChange::Adjust(_),
            } => true,
            Spawn { command } => matches!(
                shell_order(command).as_deref(),
                Some(["osd", "volume" | "brightness", "up" | "down"])
            ),
            _ => false,
        }
    }

    /// The default of `allow_when_locked` (see [`Binding::new`]).
    pub fn default_allow_when_locked(action: &Action) -> bool {
        match action {
            Action::SwitchKeyboardLayout { .. } => true,
            Action::Spawn { command } => {
                let words: Vec<&str> = command.iter().map(String::as_str).collect();
                let osd = matches!(
                    shell_order(command).as_deref(),
                    Some(
                        ["osd", "volume", "up" | "down" | "mute"]
                            | ["osd", "mic" | "microphone", "mute"]
                            | ["osd", "brightness", "up" | "down"]
                    )
                );
                let media = match words.as_slice() {
                    ["playerctl", options @ .., verb] => {
                        PLAYERCTL_VERBS.contains(verb) && options.iter().all(|o| o.starts_with('-'))
                    }
                    _ => false,
                };
                osd || media
            }
            _ => false,
        }
    }

    /// The default of `allow_inhibiting` (see [`Binding::new`]).
    pub fn default_allow_inhibiting(action: &Action) -> bool {
        match action {
            Action::ToggleKeyboardShortcutsInhibit => false,
            Action::Spawn { command } => {
                let lock = command
                    .first()
                    .is_some_and(|p| p == "victi-lock" || p.ends_with("/victi-lock"));
                let session = matches!(shell_order(command).as_deref(), Some(["session", ..]));
                !(lock || session)
            }
            _ => true,
        }
    }

    /// Whether `allow_when_locked = true` may be written for the action:
    /// a program or a keyboard layout, never a change to the windows of the
    /// locked session.
    pub fn may_work_when_locked(action: &Action) -> bool {
        matches!(action, Action::Spawn { .. } | Action::SwitchKeyboardLayout { .. })
    }

    /// A built-in binding, with the defaults.
    fn builtin(chord: &str, action: Action) -> Self {
        Binding::new(chord.parse().expect("built-in chord is valid"), action)
    }
}

/// The words after `victi-shell msg` of a command that is one of the
/// shell's orders.
fn shell_order(command: &[String]) -> Option<Vec<&str>> {
    match command {
        [program, msg, rest @ ..] if program == "victi-shell" && msg == "msg" => {
            Some(rest.iter().map(String::as_str).collect())
        }
        _ => None,
    }
}

/// What a window activation request does (a window asking for attention).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Activation {
    /// Always focus the window and show its workspace.
    Focus,
    /// Focus it if it is on the shown workspace of the focused output,
    /// otherwise mark it urgent.
    #[default]
    Smart,
    /// Only mark it urgent.
    Urgent,
}

/// The `[focus]` table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FocusConfig {
    /// Focus the window under the pointer (without raising it).
    pub follows_mouse: bool,
    pub on_activation: Activation,
}

/// A pointer button, by the name used in a pointer chord.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PointerButton {
    Left,
    Right,
    Middle,
    Back,
    Forward,
}

const BUTTONS: [(&str, PointerButton, u32); 5] = [
    ("MouseLeft", PointerButton::Left, 0x110),
    ("MouseRight", PointerButton::Right, 0x111),
    ("MouseMiddle", PointerButton::Middle, 0x112),
    ("MouseBack", PointerButton::Back, 0x113),
    ("MouseForward", PointerButton::Forward, 0x114),
];

impl PointerButton {
    /// The name in a chord, e.g. `MouseLeft`.
    pub fn name(self) -> &'static str {
        BUTTONS.iter().find(|(_, b, _)| *b == self).map_or("", |(n, _, _)| n)
    }

    /// The Linux input event code (`BTN_LEFT` is 0x110, `BTN_RIGHT` 0x111,
    /// `BTN_MIDDLE` 0x112, `BTN_SIDE` 0x113 for back, `BTN_EXTRA` 0x114 for
    /// forward), the number the Wayland pointer protocols use.
    pub fn code(self) -> u32 {
        BUTTONS.iter().find(|(_, b, _)| *b == self).map_or(0, |(_, _, c)| *c)
    }
}

/// A pointer chord: modifiers plus one button, written like `Super+MouseLeft`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PointerChord {
    pub modifiers: Modifiers,
    pub button: PointerButton,
}

impl FromStr for PointerChord {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        let parts: Vec<&str> = s.split('+').map(str::trim).collect();
        let (name, mods) = parts.split_last().expect("split yields one part");
        let button = BUTTONS
            .iter()
            .find(|(n, _, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, b, _)| *b)
            .ok_or_else(|| {
                format!(
                    "unknown button \"{name}\" in pointer chord \"{s}\" (use MouseLeft, MouseRight, MouseMiddle, MouseBack or MouseForward)"
                )
            })?;
        let mut modifiers = Modifiers::NONE;
        for m in mods {
            let (_, bit) = MODIFIER_NAMES
                .iter()
                .find(|(n, _)| n.eq_ignore_ascii_case(m))
                .ok_or_else(|| {
                    format!(
                        "unknown modifier \"{m}\" in pointer chord \"{s}\", expected one of Super, Ctrl, Alt, Shift"
                    )
                })?;
            if modifiers.contains(*bit) {
                return Err(format!("modifier \"{m}\" is repeated in pointer chord \"{s}\""));
            }
            modifiers = modifiers.union(*bit);
        }
        Ok(PointerChord { modifiers, button })
    }
}

impl fmt::Display for PointerChord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (name, bit) in MODIFIER_NAMES {
            if self.modifiers.contains(bit) {
                write!(f, "{name}+")?;
            }
        }
        f.write_str(self.button.name())
    }
}

impl Serialize for PointerChord {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for PointerChord {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?.parse().map_err(de::Error::custom)
    }
}

/// What a pointer binding does while its button is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PointerAction {
    MoveWindow,
    ResizeWindow,
}

/// One entry of `[[pointer_bindings]]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PointerBinding {
    pub chord: PointerChord,
    pub action: PointerAction,
}

impl PointerBinding {
    fn new(chord: &str, action: PointerAction) -> Self {
        PointerBinding {
            chord: chord.parse().expect("built-in pointer chord is valid"),
            action,
        }
    }
}

/// The whole of `metator.toml`.
///
/// If the file has a `bindings` (or `pointer_bindings`) list it replaces the
/// default list entirely, and so does a `rules` list the default one (the
/// password managers made secret: `rules::SECRET_APPS`). `frames.rules`
/// has no defaults.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MetatorConfig {
    #[serde(deserialize_with = "super::version")]
    pub version: u32,
    /// The mode at start (and when the file is read again with another
    /// mode, at once).
    pub mode: Mode,
    pub columns: ColumnsConfig,
    /// The layouts: which one new workspaces get, the cycle, their parameters.
    pub layout: LayoutConfig,
    /// Free windows: snapping, magnetic edges, remembered places.
    pub stacking: StackingConfig,
    /// Named workspaces, in the order written (the first is topmost).
    pub workspaces: Vec<WorkspaceConfig>,
    /// A fixed set of numbered workspaces (0: dynamic workspaces).
    pub fixed_workspaces: super::workspaces::FixedWorkspacesConfig,
    pub bindings: Vec<Binding>,
    pub focus: FocusConfig,
    pub pointer_bindings: Vec<PointerBinding>,
    /// Window rules, in the order written; every matching rule applies, a
    /// later one overriding an earlier one.
    pub rules: Vec<Rule>,
    /// Server-side window frames.
    pub frames: FramesConfig,
    /// Hot corners: the pointer resting in a monitor's corner runs an
    /// action. None by default.
    pub hot_corners: super::corners::HotCornersConfig,
    /// The overview: its zoom, the wallpaper behind it, its hot corner and
    /// swipe.
    pub overview: super::overview::OverviewConfig,
    /// Effects over every window (`[effects]`): opacity of the windows
    /// without the focus, blur behind, rounded corners, shadow, dim, a
    /// window shader. All off by default.
    pub effects: super::effects::EffectsConfig,
    /// What loading read differently from how the file says it, for the
    /// log (`victi-config check` prints them): a file written before
    /// scrolling was a mode of its own ([`MetatorConfig::resolve`]). Not
    /// part of the file.
    #[serde(skip)]
    pub notices: Vec<String>,
}

impl MetatorConfig {
    /// Reads a file as it was meant when scrolling columns were a layout of
    /// tiling mode, not a mode of their own; `table` is the file as
    /// written. Every file written then keeps its meaning:
    ///
    /// - `mode = "tiling"` (or no `mode`) with `[layout] default =
    ///   "columns"` or no `[layout] default`: scrolling mode. With another
    ///   `[layout] default`: tiling mode with that layout. `mode =
    ///   "scrolling"` and `"stacking"` are as written.
    /// - `[layout] default = "columns"`: the tiling layout is
    ///   `master-stack` (and scrolling is the start mode, as above).
    /// - `"columns"` in `[layout] cycle` is left out (a cycle of columns
    ///   alone becomes the default tiling layout alone).
    ///
    /// Rules, named workspaces and `set-layout` bindings that name
    /// `"columns"` are kept as written (metator reads them). Each reading
    /// adds a line to [`MetatorConfig::notices`].
    pub fn resolve(&mut self, table: &toml::Table) {
        let mode = table.get("mode").and_then(|v| v.as_str());
        let default = table
            .get("layout")
            .and_then(|l| l.get("default"))
            .and_then(|v| v.as_str());
        if self.layout.default == LayoutKind::Columns {
            self.layout.default = LayoutKind::MasterStack;
            self.notices.push(
                "[layout] default = \"columns\": scrolling columns are a mode of their own now (mode = \"scrolling\"); the tiling layout is master-stack"
                    .to_owned(),
            );
        }
        let columns_or_none = default.is_none_or(|d| d == LayoutKind::Columns.name());
        match mode {
            Some("tiling") if columns_or_none => {
                self.mode = Mode::Scrolling;
                self.notices.push(
                    "mode = \"tiling\" with scrolling columns as the layout (no other [layout] default): read as mode = \"scrolling\"; write [layout] default = \"master-stack\" (or another tiling layout) for tiling mode"
                        .to_owned(),
                );
            }
            None if !columns_or_none => {
                // Tiling was the default mode, and the file chose a tiling
                // layout for it.
                self.mode = Mode::Tiling;
                self.notices.push(
                    "no mode with a tiling layout as [layout] default: read as mode = \"tiling\" (write mode = \"scrolling\" for scrolling columns)"
                        .to_owned(),
                );
            }
            _ => {}
        }
        if self.layout.cycle.contains(&LayoutKind::Columns) {
            self.layout.cycle.retain(|k| k.is_tiling());
            if self.layout.cycle.is_empty() {
                self.layout.cycle.push(self.layout.default);
            }
            self.notices.push(
                "[layout] cycle: \"columns\" left out: scrolling columns are a mode of their own now (toggle-mode, set-mode), not a layout of the cycle"
                    .to_owned(),
            );
        }
    }

    /// The action of the pointer binding for `chord`, if any.
    pub fn pointer_action_for(&self, chord: &PointerChord) -> Option<PointerAction> {
        self.pointer_bindings
            .iter()
            .find(|b| &b.chord == chord)
            .map(|b| b.action)
    }

    /// The action bound to `chord`, if any.
    pub fn action_for(&self, chord: &Chord) -> Option<&Action> {
        self.bindings.iter().find(|b| &b.chord == chord).map(|b| &b.action)
    }

    /// Finds the line of a `binding "<chord>": ...` error, or of a
    /// `corner "<corner>": ...` one (its `corner = "..."` line).
    pub(crate) fn locate(source: &str, message: &str) -> Option<usize> {
        if let Some(rest) = message.strip_prefix("corner \"") {
            let name = &rest[..rest.find('"')?];
            return super::corners::corner_line(source, name);
        }
        let rest = message.strip_prefix("binding \"")?;
        let chord: Chord = rest[..rest.find('"')?].parse().ok()?;
        chord_offsets(source, &chord).first().copied()
    }

    /// Checks that cannot be expressed per field. Returns the message and the
    /// byte offset in `source` to report it at.
    pub(crate) fn validate(&self, source: &str) -> Result<(), (String, usize)> {
        for (i, b) in self.bindings.iter().enumerate() {
            let earlier = self.bindings[..i].iter().filter(|o| o.chord == b.chord).count();
            if earlier > 0 {
                let offset = chord_offsets(source, &b.chord).get(earlier).copied().unwrap_or(0);
                return Err((format!("chord \"{}\" is bound more than once", b.chord), offset));
            }
        }
        for (i, b) in self.pointer_bindings.iter().enumerate() {
            let earlier = self.pointer_bindings[..i].iter().filter(|o| o.chord == b.chord).count();
            if earlier > 0 {
                let offset = chord_offsets(source, &b.chord).get(earlier).copied().unwrap_or(0);
                return Err((format!("pointer chord \"{}\" is bound more than once", b.chord), offset));
            }
        }
        let headers = super::line_offsets(source, "[[rules]]");
        for (i, r) in self.rules.iter().enumerate() {
            if r.app_id.is_none() && r.title.is_none() {
                return Err((
                    "a [[rules]] entry needs at least one of app_id or title (use app_id = \"*\" to match every window)"
                        .to_owned(),
                    headers.get(i).copied().unwrap_or(0),
                ));
            }
        }
        super::workspaces::validate(&self.workspaces, source)?;
        self.hot_corners.validate(source)?;
        self.frames.validate(source)
    }
}

/// Byte offsets of the `chord = "..."` values in `source` that parse to `chord`
/// (key chords and pointer chords never parse as each other).
fn chord_offsets<C: FromStr + PartialEq>(source: &str, chord: &C) -> Vec<usize> {
    let mut out = Vec::new();
    let mut pos = 0;
    for line in source.split_inclusive('\n') {
        let t = line.trim_start();
        if let Some(rest) = t.strip_prefix("chord")
            && let Some(q) = rest.find('"')
            && let value = &rest[q + 1..]
            && let Some(end) = value.find('"')
            && value[..end].parse::<C>().is_ok_and(|c| &c == chord)
        {
            out.push(pos + (line.len() - rest.len()) + q);
        }
        pos += line.len();
    }
    out
}

fn words(w: &[&str]) -> Vec<String> {
    w.iter().map(|s| (*s).to_owned()).collect()
}

impl Default for MetatorConfig {
    fn default() -> Self {
        use Action::*;
        MetatorConfig {
            version: super::default_version(),
            mode: Mode::Scrolling,
            columns: ColumnsConfig::default(),
            layout: LayoutConfig::default(),
            stacking: StackingConfig::default(),
            workspaces: Vec::new(),
            fixed_workspaces: Default::default(),
            bindings: vec![
                Binding::builtin("Super+Q", CloseWindow),
                Binding::builtin("Super+Left", FocusLeft),
                Binding::builtin("Super+Right", FocusRight),
                Binding::builtin("Super+Up", FocusUp),
                Binding::builtin("Super+Down", FocusDown),
                Binding::builtin("Super+Shift+Left", MoveColumnLeft),
                Binding::builtin("Super+Shift+Right", MoveColumnRight),
                Binding::builtin("Super+Space", ToggleMode),
                Binding::builtin("Super+F", ToggleFloating),
                Binding::builtin("Super+Page_Up", SwitchWorkspaceUp),
                Binding::builtin("Super+Page_Down", SwitchWorkspaceDown),
                Binding::builtin("Super+bracketleft", ConsumeIntoColumnLeft),
                Binding::builtin("Super+bracketright", ConsumeIntoColumnRight),
                Binding::builtin("Super+period", ExpelFromColumn),
                Binding::builtin("Super+equal", GrowColumn),
                Binding::builtin("Super+minus", ShrinkColumn),
                Binding::builtin("Super+Shift+Page_Up", MoveWindowToWorkspaceUp),
                Binding::builtin("Super+Shift+Page_Down", MoveWindowToWorkspaceDown),
                Binding::builtin("Super+Ctrl+Left", FocusOutputLeft),
                Binding::builtin("Super+Ctrl+Right", FocusOutputRight),
                Binding::builtin("Super+M", ToggleMaximize),
                Binding::builtin("Super+Shift+F", ToggleFullscreen),
                Binding::builtin("Super+Ctrl+Shift+Left", MoveWindowToOutputLeft),
                Binding::builtin("Super+Ctrl+Shift+Right", MoveWindowToOutputRight),
                Binding::builtin("Alt+Tab", SwitcherNext),
                Binding::builtin("Alt+Shift+Tab", SwitcherPrevious),
                Binding::builtin("Super+Tab", ToggleOverview),
                Binding::builtin("Super+1", FocusWorkspace { workspace: 1 }),
                Binding::builtin("Super+2", FocusWorkspace { workspace: 2 }),
                Binding::builtin("Super+3", FocusWorkspace { workspace: 3 }),
                Binding::builtin("Super+4", FocusWorkspace { workspace: 4 }),
                Binding::builtin("Super+5", FocusWorkspace { workspace: 5 }),
                Binding::builtin("Super+6", FocusWorkspace { workspace: 6 }),
                Binding::builtin("Super+7", FocusWorkspace { workspace: 7 }),
                Binding::builtin("Super+8", FocusWorkspace { workspace: 8 }),
                Binding::builtin("Super+9", FocusWorkspace { workspace: 9 }),
                // metator's own: layouts, columns, snapping, workspaces and the
                // scratchpad. Their chords are free of the ones above.
                Binding::builtin("Super+Shift+Space", NextLayout),
                Binding::builtin("Super+Ctrl+Space", PreviousLayout),
                Binding::builtin("Super+Shift+Up", SwapUp),
                Binding::builtin("Super+Shift+Down", SwapDown),
                Binding::builtin("Super+I", IncreaseMasters),
                Binding::builtin("Super+Shift+I", DecreaseMasters),
                Binding::builtin("Super+O", RotateLayout),
                Binding::builtin("Super+R", CycleColumnWidth),
                Binding::builtin("Super+Shift+R", CycleColumnWidthBack),
                Binding::builtin("Super+W", ToggleTabbedColumn),
                Binding::builtin("Super+C", CentreColumn),
                Binding::builtin("Super+Ctrl+Page_Up", MoveColumnToWorkspaceUp),
                Binding::builtin("Super+Ctrl+Page_Down", MoveColumnToWorkspaceDown),
                Binding::builtin("Super+Alt+Left", SnapLeft),
                Binding::builtin("Super+Alt+Right", SnapRight),
                Binding::builtin("Super+Alt+Up", SnapUp),
                Binding::builtin("Super+Alt+Down", SnapDown),
                Binding::builtin("Super+Shift+T", ToggleAlwaysOnTop),
                Binding::builtin("Super+Shift+A", ToggleOnAllWorkspaces),
                Binding::builtin("Super+Alt+Shift+Left", MoveWorkspaceToOutputLeft),
                Binding::builtin("Super+Alt+Shift+Right", MoveWorkspaceToOutputRight),
                Binding::builtin("Super+grave", FocusWorkspacePrevious),
                Binding::builtin("Super+Shift+minus", MoveToScratchpad),
                Binding::builtin("Super+S", ToggleScratchpad),
                // The strip: its ends, the free width, floating and tiled
                // windows, whole columns and windows to a workspace by number.
                Binding::builtin("Super+Home", FocusColumnFirst),
                Binding::builtin("Super+End", FocusColumnLast),
                Binding::builtin("Super+Ctrl+Home", MoveColumnToFirst),
                Binding::builtin("Super+Ctrl+End", MoveColumnToLast),
                Binding::builtin("Super+Ctrl+F", ExpandColumnToAvailableWidth),
                Binding::builtin("Super+Ctrl+C", CentreVisibleColumns),
                Binding::builtin("Super+Ctrl+R", ResetWindowHeight),
                Binding::builtin("Super+Shift+V", SwitchFocusFloatingTiling),
                Binding::builtin("Super+Shift+1", MoveWindowToWorkspace { workspace: 1 }),
                Binding::builtin("Super+Shift+2", MoveWindowToWorkspace { workspace: 2 }),
                Binding::builtin("Super+Shift+3", MoveWindowToWorkspace { workspace: 3 }),
                Binding::builtin("Super+Shift+4", MoveWindowToWorkspace { workspace: 4 }),
                Binding::builtin("Super+Shift+5", MoveWindowToWorkspace { workspace: 5 }),
                Binding::builtin("Super+Shift+6", MoveWindowToWorkspace { workspace: 6 }),
                Binding::builtin("Super+Shift+7", MoveWindowToWorkspace { workspace: 7 }),
                Binding::builtin("Super+Shift+8", MoveWindowToWorkspace { workspace: 8 }),
                Binding::builtin("Super+Shift+9", MoveWindowToWorkspace { workspace: 9 }),
                Binding::builtin("Super+Ctrl+1", MoveColumnToWorkspace { workspace: 1 }),
                Binding::builtin("Super+Ctrl+2", MoveColumnToWorkspace { workspace: 2 }),
                Binding::builtin("Super+Ctrl+3", MoveColumnToWorkspace { workspace: 3 }),
                Binding::builtin("Super+Ctrl+4", MoveColumnToWorkspace { workspace: 4 }),
                Binding::builtin("Super+Ctrl+5", MoveColumnToWorkspace { workspace: 5 }),
                Binding::builtin("Super+Ctrl+6", MoveColumnToWorkspace { workspace: 6 }),
                Binding::builtin("Super+Ctrl+7", MoveColumnToWorkspace { workspace: 7 }),
                Binding::builtin("Super+Ctrl+8", MoveColumnToWorkspace { workspace: 8 }),
                Binding::builtin("Super+Ctrl+9", MoveColumnToWorkspace { workspace: 9 }),
                // The default terminal (xdg-terminals.list, which Settings'
                // Default apps writes), opened by the shell's command, and
                // the shell and the lock: the programs are looked up on the
                // PATH metator was started with (the session's own first).
                Binding::builtin(
                    "Super+Return",
                    Spawn {
                        command: words(&["victi-shell", "terminal"]),
                    },
                ),
                Binding::builtin(
                    "Super+D",
                    Spawn {
                        command: words(&["victi-shell", "msg", "launcher", "toggle"]),
                    },
                ),
                Binding::builtin(
                    "Super+L",
                    Spawn {
                        command: words(&["victi-lock"]),
                    },
                ),
                Binding::builtin(
                    "Super+N",
                    Spawn {
                        command: words(&["victi-shell", "msg", "notifications", "centre"]),
                    },
                ),
                Binding::builtin(
                    "Super+B",
                    Spawn {
                        command: words(&["victi-shell", "msg", "bar", "focus"]),
                    },
                ),
                // The keys of the shell's features: the volume and backlight
                // keys, screenshots, the session menu, the clipboard history
                // and the player.
                Binding::builtin(
                    "XF86AudioRaiseVolume",
                    Spawn {
                        command: words(&["victi-shell", "msg", "osd", "volume", "up"]),
                    },
                ),
                Binding::builtin(
                    "XF86AudioLowerVolume",
                    Spawn {
                        command: words(&["victi-shell", "msg", "osd", "volume", "down"]),
                    },
                ),
                Binding::builtin(
                    "XF86AudioMute",
                    Spawn {
                        command: words(&["victi-shell", "msg", "osd", "volume", "mute"]),
                    },
                ),
                Binding::builtin(
                    "XF86AudioMicMute",
                    Spawn {
                        command: words(&["victi-shell", "msg", "osd", "mic", "mute"]),
                    },
                ),
                Binding::builtin(
                    "XF86MonBrightnessUp",
                    Spawn {
                        command: words(&["victi-shell", "msg", "osd", "brightness", "up"]),
                    },
                ),
                Binding::builtin(
                    "XF86MonBrightnessDown",
                    Spawn {
                        command: words(&["victi-shell", "msg", "osd", "brightness", "down"]),
                    },
                ),
                Binding::builtin(
                    "Print",
                    Spawn {
                        command: words(&["victi-shell", "msg", "screenshot", "region"]),
                    },
                ),
                Binding::builtin(
                    "Shift+Print",
                    Spawn {
                        command: words(&["victi-shell", "msg", "screenshot", "output"]),
                    },
                ),
                Binding::builtin(
                    "Super+Shift+S",
                    Spawn {
                        command: words(&["victi-shell", "msg", "screenshot", "region"]),
                    },
                ),
                Binding::builtin(
                    "Super+Shift+W",
                    Spawn {
                        command: words(&["victi-shell", "msg", "screenshot", "window"]),
                    },
                ),
                Binding::builtin(
                    "Super+Escape",
                    Spawn {
                        command: words(&["victi-shell", "msg", "session"]),
                    },
                ),
                Binding::builtin(
                    "Super+V",
                    Spawn {
                        command: words(&["victi-shell", "msg", "clipboard"]),
                    },
                ),
                // The full-screen player: Super+Alt+M, and the keyboard's
                // media key where it has one.
                Binding::builtin(
                    "Super+Alt+M",
                    Spawn {
                        command: words(&["victi-shell", "msg", "player", "toggle"]),
                    },
                ),
                Binding::builtin(
                    "XF86AudioMedia",
                    Spawn {
                        command: words(&["victi-shell", "msg", "player", "toggle"]),
                    },
                ),
                // The way out of a window that takes every key (a virtual
                // machine, a remote desktop): niri's Mod+Escape is the
                // session menu here.
                Binding::builtin("Super+Shift+Escape", ToggleKeyboardShortcutsInhibit),
            ],
            focus: FocusConfig::default(),
            pointer_bindings: vec![
                PointerBinding::new("Super+MouseLeft", PointerAction::MoveWindow),
                PointerBinding::new("Super+MouseRight", PointerAction::ResizeWindow),
            ],
            rules: super::rules::default_rules(),
            frames: FramesConfig::default(),
            hot_corners: super::corners::HotCornersConfig::default(),
            overview: super::overview::OverviewConfig::default(),
            effects: Default::default(),
            notices: Vec::new(),
        }
    }
}
