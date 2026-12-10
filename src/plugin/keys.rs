//! A plugin's keys (victi-session's docs/plugins.md, "Keys"): the
//! shortcuts it declares, the keyboard mode it may hold for a moment, the
//! remap tables it may ask for, and the person's own choices for its
//! shortcuts (`[plugins.keys]` of victi.toml).
//!
//! What is checked here, at install and at every load, is the whole of
//! what a plugin can ask: a chord the session needs (the lock, the way out
//! of a window that takes every key, VT switching, the emergency
//! combinations, the remap panic combination) is refused, as is a remap
//! that would take Escape away, and every list has a cap. What the
//! compositor and the window manager are told is built from what passed.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use crate::schema::metator::{Chord, Modifiers};

/// The combination that drops every remap at once, whatever a plugin did:
/// Escape cannot be remapped, so it always reaches the compositor.
pub const PANIC: &str = "Ctrl+Alt+Shift+Escape";

/// How many shortcuts a plugin may declare.
pub const MAX_ACTIONS: usize = 16;
/// How many keys a keyboard mode's table may list.
pub const MAX_MODE_KEYS: usize = 32;
/// How many remaps a plugin may ask for, and in how many layers.
pub const MAX_REMAPS: usize = 64;
pub const MAX_LAYERS: usize = 4;
/// A keyboard mode's timeout: its default and the hard maximum, in seconds.
pub const MODE_TIMEOUT: f64 = 10.0;
pub const MODE_TIMEOUT_MAX: f64 = 60.0;

/// `[[keys.actions]]`: a shortcut the plugin declares.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyAction {
    /// What the plugin hears (`on("key", name)`): lower-case letters,
    /// digits and '-'.
    pub name: String,
    /// What Settings and the consent call it.
    pub label: String,
    /// The combination it proposes; none: the person gives one in Settings.
    #[serde(default)]
    pub chord: Option<String>,
}

/// What a keyboard mode does with a key its table does not list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Unlisted {
    /// The mode ends; the key does nothing.
    #[default]
    End,
    /// The key is swallowed; the mode goes on.
    Swallow,
}

/// `[keys.mode]`: the keyboard mode (grant `keyboard_mode`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModeSpec {
    /// The declared action that may start it (`victi.keys.mode()` from
    /// that action's handler, and only then).
    pub action: String,
    /// What the indicator says while it lasts.
    #[serde(default)]
    pub label: String,
    /// Seconds without a key before it ends (default 10, at most 60).
    #[serde(default = "mode_timeout")]
    pub timeout: f64,
    #[serde(default)]
    pub unlisted: Unlisted,
    /// Key → the action name the plugin hears (`on("mode", name)`).
    pub keys: BTreeMap<String, String>,
    /// Action name → what the mode's panel calls it (one line of at most
    /// 40); an action without one is shown by its name.
    #[serde(default)]
    pub labels: BTreeMap<String, String>,
}

impl ModeSpec {
    /// What the panel says for `action`.
    pub fn label_of<'a>(&'a self, action: &'a str) -> &'a str {
        self.labels.get(action).map_or(action, String::as_str)
    }
}

fn mode_timeout() -> f64 {
    MODE_TIMEOUT
}

/// `[[keys.remap]]`: one key made another (grant `remap_keys`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Remap {
    /// For the windows of this app (its app id, as the window rules match
    /// it); empty: every window.
    #[serde(default)]
    pub app: String,
    /// The layer it belongs to: `base` (the default, on while the plugin
    /// runs) or one the plugin switches to with an action.
    #[serde(default = "base_layer")]
    pub layer: String,
    pub from: String,
    pub to: String,
}

fn base_layer() -> String {
    "base".into()
}

/// `[keys]`.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeysPart {
    #[serde(default)]
    pub actions: Vec<KeyAction>,
    #[serde(default)]
    pub mode: Option<ModeSpec>,
    #[serde(default)]
    pub remap: Vec<Remap>,
}

/// Whether `name` may name an action, a layer or a mode's action.
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 32
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !name.starts_with('-')
}

/// Why `chord` is one the session keeps for itself, or `None`.
pub fn reserved(chord: &Chord) -> Option<&'static str> {
    let ctrl_alt = chord.modifiers.contains(Modifiers::CTRL.union(Modifiers::ALT));
    let key = chord.key.as_str();
    if key == "Escape" {
        return Some(
            "Escape always reaches the session (it ends a keyboard mode; with modifiers it is the session menu, the way out of a window that takes every key, and the remap panic combination)",
        );
    }
    if ctrl_alt
        && key
            .strip_prefix('F')
            .is_some_and(|n| n.parse::<u8>().is_ok_and(|n| (1..=12).contains(&n)))
    {
        return Some("Ctrl+Alt+F1 to F12 switch virtual terminals");
    }
    if ctrl_alt && matches!(key, "Delete" | "BackSpace") {
        return Some("Ctrl+Alt+Delete and Ctrl+Alt+BackSpace are emergency combinations");
    }
    if key == "Print" && chord.modifiers.contains(Modifiers::ALT) {
        return Some("Alt+Print is the kernel's emergency key (SysRq)");
    }
    if chord.modifiers == Modifiers::SUPER && key == "L" {
        return Some("Super+L locks the session");
    }
    None
}

/// Windows that ask for a secret or a choice only the person may make: the
/// session's and other desktops' password, polkit and secret-service
/// prompts. While one is shown no plugin's keyboard mode starts (and one
/// that runs ends), and plugins' remaps and screen grants never touch it.
/// Matched on the window's app id; VictiDE's own dialogs (the polkit
/// dialog, the portal's pickers, the network agent) are exclusive layer
/// surfaces, which are refused as a class.
pub const PROTECTED_APPS: &[&str] = &[
    "gcr-prompter",
    "org.gnome.keyring.SystemPrompter",
    "pinentry",
    "pinentry-gtk",
    "pinentry-gtk-2",
    "pinentry-gnome3",
    "pinentry-qt",
    "pinentry-qt5",
    "org.kde.ksecretd",
    "org.kde.kwalletd5",
    "org.kde.kwalletd6",
    "org.kde.polkit-kde-authentication-agent-1",
    "polkit-gnome-authentication-agent-1",
    "lxqt-policykit-agent",
    "mate-polkit",
    "xfce-polkit",
    "hyprpolkitagent",
    "org.freedesktop.impl.portal.desktop.gtk",
    "org.freedesktop.impl.portal.desktop.kde",
    "xdg-desktop-portal-gtk",
    "xdg-desktop-portal-kde",
    "xdg-desktop-portal-gnome",
];

/// Whether a window of `app_id` is one of [`PROTECTED_APPS`] (or a
/// `pinentry-` of any toolkit).
pub fn protected_app(app_id: &str) -> bool {
    let a = app_id.trim();
    PROTECTED_APPS.iter().any(|p| p.eq_ignore_ascii_case(a)) || a.to_ascii_lowercase().starts_with("pinentry-")
}

/// Whether a shortcut on `chord` would take a key from typing: a letter,
/// digit, space, Return, Tab or punctuation needs Super, Ctrl or Alt.
fn types_text(chord: &Chord) -> bool {
    let held = chord.modifiers.contains(Modifiers::SUPER)
        || chord.modifiers.contains(Modifiers::CTRL)
        || chord.modifiers.contains(Modifiers::ALT);
    let free = chord.key.starts_with("XF86")
        || chord.key.strip_prefix('F').is_some_and(|n| n.parse::<u8>().is_ok())
        || matches!(
            chord.key.as_str(),
            "Print" | "Insert" | "Home" | "End" | "Page_Up" | "Page_Down"
        );
    !held && !free
}

/// A shortcut's chord, checked: parsed, not reserved, not one that types.
pub fn shortcut(chord: &str) -> Result<Chord, String> {
    let c: Chord = chord.parse()?;
    if let Some(why) = reserved(&c) {
        return Err(format!("\"{chord}\" is kept by the session: {why}"));
    }
    if types_text(&c) {
        return Err(format!(
            "\"{chord}\" would take a key from typing: a shortcut has Super, Ctrl or Alt (or is a function or media key)"
        ));
    }
    Ok(c)
}

fn one_line(what: &str, text: &str, max: usize) -> Result<(), String> {
    if text.trim().is_empty()
        || text.chars().count() > max
        || text.chars().any(|c| c.is_control() || super::manifest::hidden_char(c))
    {
        return Err(format!(
            "{what}: one line of 1 to {max} characters, none that turns text round or hides in it"
        ));
    }
    Ok(())
}

impl KeysPart {
    pub fn is_empty(&self) -> bool {
        self.actions.is_empty() && self.mode.is_none() && self.remap.is_empty()
    }

    pub fn action(&self, name: &str) -> Option<&KeyAction> {
        self.actions.iter().find(|a| a.name == name)
    }

    /// The layers its remaps are in, `base` first if it has one.
    pub fn layers(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for r in &self.remap {
            if !out.contains(&r.layer.as_str()) {
                out.push(&r.layer);
            }
        }
        out.sort_by_key(|l| (*l != "base", *l));
        out
    }

    /// Every check of `[keys]`, with the grants it needs.
    pub fn validate(&self, keyboard_mode: bool, remap_keys: bool) -> Result<(), String> {
        if self.actions.len() > MAX_ACTIONS {
            return Err(format!("keys.actions: at most {MAX_ACTIONS} shortcuts"));
        }
        let mut names = BTreeSet::new();
        let mut chords = BTreeSet::new();
        for a in &self.actions {
            if !valid_name(&a.name) {
                return Err(format!(
                    "keys.actions: \"{}\" is not an action's name (lower-case letters, digits and '-', at most 32)",
                    a.name
                ));
            }
            if !names.insert(a.name.as_str()) {
                return Err(format!("keys.actions: \"{}\" is listed twice", a.name));
            }
            one_line(&format!("keys.actions \"{}\" label", a.name), &a.label, 60)?;
            if let Some(c) = &a.chord {
                let c = shortcut(c).map_err(|e| format!("keys.actions \"{}\": {e}", a.name))?;
                if c.to_string() == PANIC {
                    return Err(format!("keys.actions \"{}\": {PANIC} drops every remap", a.name));
                }
                if !chords.insert(c.to_string()) {
                    return Err(format!("keys.actions: \"{c}\" is proposed twice"));
                }
            }
        }
        match (&self.mode, keyboard_mode) {
            (Some(_), false) => {
                return Err("keys.mode: a keyboard mode needs permissions.keyboard_mode = true".into());
            }
            (None, true) => {
                return Err("permissions.keyboard_mode: for a plugin with a [keys.mode]".into());
            }
            (Some(m), true) => self.validate_mode(m)?,
            (None, false) => {}
        }
        match (self.remap.is_empty(), remap_keys) {
            (false, false) => return Err("keys.remap: remapping keys needs permissions.remap_keys = true".into()),
            (true, true) => return Err("permissions.remap_keys: for a plugin with [[keys.remap]]".into()),
            _ => {}
        }
        self.validate_remaps()
    }

    fn validate_mode(&self, m: &ModeSpec) -> Result<(), String> {
        if self.action(&m.action).is_none() {
            return Err(format!(
                "keys.mode.action: \"{}\" is not one of keys.actions (a mode starts only from the plugin's own shortcut)",
                m.action
            ));
        }
        if !(1.0..=MODE_TIMEOUT_MAX).contains(&m.timeout) {
            return Err(format!(
                "keys.mode.timeout: 1 to {MODE_TIMEOUT_MAX} seconds, found {}",
                m.timeout
            ));
        }
        if !m.label.is_empty() {
            one_line("keys.mode.label", &m.label, 40)?;
        }
        if m.keys.is_empty() || m.keys.len() > MAX_MODE_KEYS {
            return Err(format!("keys.mode.keys: 1 to {MAX_MODE_KEYS} keys"));
        }
        for (key, action) in &m.keys {
            let c: Chord = key.parse().map_err(|e| format!("keys.mode.keys: {e}"))?;
            if c.modifiers != Modifiers::NONE && c.modifiers != Modifiers::SHIFT {
                return Err(format!(
                    "keys.mode.keys: \"{key}\": a mode's key is a key alone, or with Shift"
                ));
            }
            if c.key == "Escape" {
                return Err("keys.mode.keys: Escape always ends the mode; it cannot be listed".into());
            }
            // Shift with a digit or a sign is another sign on each layout.
            let named = c.key.chars().count() > 1;
            let letter = c.key.chars().all(|ch| ch.is_ascii_alphabetic());
            if c.modifiers == Modifiers::SHIFT && !(named || letter) {
                return Err(format!(
                    "keys.mode.keys: \"{key}\": Shift goes with a letter or a named key (Return, Left, F5…)"
                ));
            }
            if !valid_name(action) {
                return Err(format!("keys.mode.keys: \"{action}\" is not an action's name"));
            }
        }
        let keys: BTreeSet<String> = m
            .keys
            .keys()
            .filter_map(|k| k.parse::<Chord>().ok())
            .map(|c| c.to_string())
            .collect();
        if keys.len() != m.keys.len() {
            return Err("keys.mode.keys: a key is listed twice".into());
        }
        for (action, label) in &m.labels {
            if !m.keys.values().any(|a| a == action) {
                return Err(format!("keys.mode.labels: \"{action}\" is none of the mode's actions"));
            }
            one_line(&format!("keys.mode.labels \"{action}\""), label, 40)?;
        }
        Ok(())
    }

    fn validate_remaps(&self) -> Result<(), String> {
        if self.remap.len() > MAX_REMAPS {
            return Err(format!("keys.remap: at most {MAX_REMAPS} remaps"));
        }
        let layers = self.layers();
        if layers.len() > MAX_LAYERS {
            return Err(format!("keys.remap: at most {MAX_LAYERS} layers"));
        }
        let mut seen = BTreeSet::new();
        for r in &self.remap {
            if !valid_name(&r.layer) {
                return Err(format!("keys.remap: \"{}\" is not a layer's name", r.layer));
            }
            if r.app.len() > 128 || r.app.chars().any(|c| c.is_control() || c.is_whitespace()) {
                return Err(format!("keys.remap: \"{}\" is not an app id", r.app));
            }
            let from: Chord = r.from.parse().map_err(|e| format!("keys.remap: {e}"))?;
            let to: Chord = r.to.parse().map_err(|e| format!("keys.remap: {e}"))?;
            for (what, c) in [("from", &from), ("to", &to)] {
                if let Some(why) = reserved(c) {
                    // Escape may be what a key becomes; never what goes.
                    if !(what == "to" && c.key == "Escape" && c.modifiers == Modifiers::NONE) {
                        return Err(format!("keys.remap: {what} \"{c}\": kept by the session: {why}"));
                    }
                }
            }
            if from.to_string() == PANIC || to.to_string() == PANIC {
                return Err(format!("keys.remap: {PANIC} drops every remap; it is never remapped"));
            }
            if from == to {
                return Err(format!("keys.remap: \"{from}\" is remapped to itself"));
            }
            if !seen.insert((r.app.as_str(), r.layer.as_str(), from.to_string())) {
                return Err(format!(
                    "keys.remap: \"{from}\" is remapped twice in layer \"{}\"{}",
                    r.layer,
                    if r.app.is_empty() {
                        String::new()
                    } else {
                        format!(" for {}", r.app)
                    }
                ));
            }
        }
        Ok(())
    }
}

/// The consent's words for a keyboard mode.
pub fn mode_words(m: &ModeSpec) -> String {
    format!(
        "CAN TAKE THE KEYBOARD FOR A MOMENT (a keyboard mode): after its shortcut, the {} keys it lists go to it instead of your windows, {} other key, until Escape or {} seconds without a key; it is never told what you type, and a panel shows its keys while it lasts",
        m.keys.len(),
        match m.unlisted {
            Unlisted::End => "ended by any",
            Unlisted::Swallow => "swallowing any",
        },
        m.timeout
    )
}

/// The consent's words for remap tables.
pub fn remap_words(k: &KeysPart) -> String {
    let apps: BTreeSet<&str> = k.remap.iter().map(|r| r.app.as_str()).collect();
    let whom = if apps.contains("") {
        "in every window".to_owned()
    } else {
        format!("in {}", apps.into_iter().collect::<Vec<_>>().join(", "))
    };
    format!(
        "CHANGES WHAT KEYS DO: {} of them, {whom} (never at the lock screen or in a password dialog; turn it off in Settings, Keyboard, or with {PANIC})",
        k.remap.len()
    )
}

/// The consent's words for its shortcuts.
pub fn shortcut_words(k: &KeysPart) -> Option<String> {
    if k.actions.is_empty() {
        return None;
    }
    let each: Vec<String> = k
        .actions
        .iter()
        .map(|a| match &a.chord {
            Some(c) => format!("{c} ({})", a.label),
            None => format!("{} (no key until you give one)", a.label),
        })
        .collect();
    Some(format!("adds keyboard shortcuts: {}", each.join(", ")))
}

/// The person's own keys for plugins' shortcuts, `[plugins.keys.ID]` of
/// victi.toml:
///
/// ```toml
/// [plugins.keys."org.example.switcher"]
/// switch = "Super+grave"     # its key now
/// other = ""                 # removed
/// ```
pub type Overrides = BTreeMap<String, BTreeMap<String, String>>;

/// One plugin shortcut, as it stands.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Bound {
    pub plugin: String,
    pub action: String,
    pub label: String,
    /// The chord it has; `None`: unbound (see `note`).
    pub chord: Option<String>,
    /// What it proposes.
    pub proposed: Option<String>,
    /// Why it has no key, or that the person chose it.
    pub note: String,
}

/// The shortcuts of the enabled plugins, in the order given: each the
/// person's key, else the one it proposes, unless that is taken. A chord
/// already bound (`taken`: the window manager's bindings, as metator.toml
/// and its defaults make them, and those of a plugin before it) wins; the
/// plugin's stays unbound, with a note saying by what.
pub fn effective<'a>(
    plugins: impl IntoIterator<Item = (&'a str, &'a KeysPart)>,
    overrides: &Overrides,
    taken: &[(Chord, String)],
) -> Vec<Bound> {
    let mut used: Vec<(Chord, String)> = taken.to_vec();
    let mut out = Vec::new();
    for (id, keys) in plugins {
        let mine = overrides.get(id);
        for a in &keys.actions {
            let chosen = mine.and_then(|m| m.get(&a.name));
            let (wanted, why) = match chosen {
                Some(c) if c.is_empty() => (None, "removed in Settings".to_owned()),
                Some(c) => (Some(c.clone()), "chosen in Settings".to_owned()),
                None => (a.chord.clone(), String::new()),
            };
            let mut b = Bound {
                plugin: id.to_owned(),
                action: a.name.clone(),
                label: a.label.clone(),
                chord: None,
                proposed: a.chord.clone(),
                note: why,
            };
            match wanted.as_deref().map(shortcut) {
                None => {
                    if b.note.is_empty() {
                        b.note = "no key: give it one in Settings".into();
                    }
                }
                Some(Err(e)) => b.note = e,
                Some(Ok(c)) => match used.iter().find(|(u, _)| *u == c) {
                    Some((_, by)) => b.note = format!("{c} is already {by}: not bound"),
                    None => {
                        used.push((c.clone(), format!("{}'s \"{}\"", id, a.label)));
                        b.chord = Some(c.to_string());
                    }
                },
            }
            out.push(b);
        }
    }
    out
}
