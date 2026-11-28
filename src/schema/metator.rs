//! `metator.toml`: the window manager's mode, layout and key bindings.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

/// Which arrangement is active at start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    #[default]
    Tiling,
    Stacking,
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
    ("XF86AudioPlay", 0x1008_ff14),
    ("XF86AudioNext", 0x1008_ff17),
    ("XF86AudioPrev", 0x1008_ff16),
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
            return if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() as u32 } else { 0 };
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
                    format!(
                        "unknown modifier \"{m}\" in chord \"{s}\", expected one of Super, Ctrl, Alt, Shift"
                    )
                })?;
            if modifiers.contains(*bit) {
                return Err(format!("modifier \"{m}\" is repeated in chord \"{s}\""));
            }
            modifiers = modifiers.union(*bit);
        }
        let key = Chord::canonical_key(key).ok_or_else(|| {
            format!(
                "unknown key name \"{key}\" in chord \"{s}\" (use a letter, a digit, F1 to F24, or a name such as Return, Left, Page_Up, comma)"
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
    ToggleMode,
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
    /// Run a program: the first element is the program, the rest its arguments.
    Spawn { command: Vec<String> },
}

/// The `action` names as they appear in the file.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum ActionName {
    CloseWindow,
    FocusLeft,
    FocusRight,
    FocusUp,
    FocusDown,
    MoveColumnLeft,
    MoveColumnRight,
    ToggleMode,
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
    Spawn,
}

/// One entry of `[[bindings]]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    pub chord: Chord,
    pub action: Action,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBinding {
    chord: Chord,
    action: ActionName,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    command: Option<Vec<String>>,
}

impl TryFrom<RawBinding> for Binding {
    type Error = String;
    fn try_from(r: RawBinding) -> Result<Self, String> {
        use ActionName as N;
        let chord = r.chord;
        let action = match (r.action, r.command) {
            (N::Spawn, Some(command)) if !command.is_empty() && !command[0].is_empty() => {
                Action::Spawn { command }
            }
            (N::Spawn, _) => {
                return Err(format!(
                    "binding \"{chord}\": action \"spawn\" needs a non-empty command = [\"program\", \"arg\", ...]"
                ));
            }
            (_, Some(_)) => {
                return Err(format!(
                    "binding \"{chord}\": only action \"spawn\" takes a command"
                ));
            }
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
        };
        Ok(Binding { chord, action })
    }
}

impl From<&Binding> for RawBinding {
    fn from(b: &Binding) -> Self {
        use ActionName as N;
        let (action, command) = match &b.action {
            Action::CloseWindow => (N::CloseWindow, None),
            Action::FocusLeft => (N::FocusLeft, None),
            Action::FocusRight => (N::FocusRight, None),
            Action::FocusUp => (N::FocusUp, None),
            Action::FocusDown => (N::FocusDown, None),
            Action::MoveColumnLeft => (N::MoveColumnLeft, None),
            Action::MoveColumnRight => (N::MoveColumnRight, None),
            Action::ToggleMode => (N::ToggleMode, None),
            Action::ToggleFloating => (N::ToggleFloating, None),
            Action::SwitchWorkspaceUp => (N::SwitchWorkspaceUp, None),
            Action::SwitchWorkspaceDown => (N::SwitchWorkspaceDown, None),
            Action::ConsumeIntoColumnLeft => (N::ConsumeIntoColumnLeft, None),
            Action::ConsumeIntoColumnRight => (N::ConsumeIntoColumnRight, None),
            Action::ExpelFromColumn => (N::ExpelFromColumn, None),
            Action::GrowColumn => (N::GrowColumn, None),
            Action::ShrinkColumn => (N::ShrinkColumn, None),
            Action::MoveWindowToWorkspaceUp => (N::MoveWindowToWorkspaceUp, None),
            Action::MoveWindowToWorkspaceDown => (N::MoveWindowToWorkspaceDown, None),
            Action::FocusOutputLeft => (N::FocusOutputLeft, None),
            Action::FocusOutputRight => (N::FocusOutputRight, None),
            Action::Spawn { command } => (N::Spawn, Some(command.clone())),
        };
        RawBinding {
            chord: b.chord.clone(),
            action,
            command,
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

impl Binding {
    fn new(chord: &str, action: Action) -> Self {
        Binding {
            chord: chord.parse().expect("built-in chord is valid"),
            action,
        }
    }
}

/// The whole of `metator.toml`.
///
/// If the file has a `bindings` list it replaces the default list entirely.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MetatorConfig {
    #[serde(deserialize_with = "super::version")]
    pub version: u32,
    /// Arrangement at start.
    pub mode: Mode,
    pub columns: ColumnsConfig,
    pub bindings: Vec<Binding>,
}

impl MetatorConfig {
    /// The action bound to `chord`, if any.
    pub fn action_for(&self, chord: &Chord) -> Option<&Action> {
        self.bindings.iter().find(|b| &b.chord == chord).map(|b| &b.action)
    }

    /// Finds the line of a `binding "<chord>": ...` error.
    pub(crate) fn locate(source: &str, message: &str) -> Option<usize> {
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
                let offset = chord_offsets(source, &b.chord)
                    .get(earlier)
                    .copied()
                    .unwrap_or(0);
                return Err((format!("chord \"{}\" is bound more than once", b.chord), offset));
            }
        }
        Ok(())
    }
}

/// Byte offsets of the `chord = "..."` values in `source` that parse to `chord`.
fn chord_offsets(source: &str, chord: &Chord) -> Vec<usize> {
    let mut out = Vec::new();
    let mut pos = 0;
    for line in source.split_inclusive('\n') {
        let t = line.trim_start();
        if let Some(rest) = t.strip_prefix("chord")
            && let Some(q) = rest.find('"')
            && let value = &rest[q + 1..]
            && let Some(end) = value.find('"')
            && value[..end].parse::<Chord>().as_ref() == Ok(chord)
        {
            out.push(pos + (line.len() - rest.len()) + q);
        }
        pos += line.len();
    }
    out
}

impl Default for MetatorConfig {
    fn default() -> Self {
        use Action::*;
        MetatorConfig {
            version: super::default_version(),
            mode: Mode::Tiling,
            columns: ColumnsConfig::default(),
            bindings: vec![
                Binding::new("Super+Q", CloseWindow),
                Binding::new("Super+Left", FocusLeft),
                Binding::new("Super+Right", FocusRight),
                Binding::new("Super+Up", FocusUp),
                Binding::new("Super+Down", FocusDown),
                Binding::new("Super+Shift+Left", MoveColumnLeft),
                Binding::new("Super+Shift+Right", MoveColumnRight),
                Binding::new("Super+Space", ToggleMode),
                Binding::new("Super+F", ToggleFloating),
                Binding::new("Super+Page_Up", SwitchWorkspaceUp),
                Binding::new("Super+Page_Down", SwitchWorkspaceDown),
                Binding::new("Super+bracketleft", ConsumeIntoColumnLeft),
                Binding::new("Super+bracketright", ConsumeIntoColumnRight),
                Binding::new("Super+period", ExpelFromColumn),
                Binding::new("Super+equal", GrowColumn),
                Binding::new("Super+minus", ShrinkColumn),
                Binding::new("Super+Shift+Page_Up", MoveWindowToWorkspaceUp),
                Binding::new("Super+Shift+Page_Down", MoveWindowToWorkspaceDown),
                Binding::new("Super+Ctrl+Left", FocusOutputLeft),
                Binding::new("Super+Ctrl+Right", FocusOutputRight),
                Binding::new(
                    "Super+Return",
                    Spawn {
                        command: vec!["foot".to_owned()],
                    },
                ),
            ],
        }
    }
}
