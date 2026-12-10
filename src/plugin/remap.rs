//! A plugin's key remap tables (grant `remap_keys`; victi-session's
//! docs/plugins.md, "Key remaps"): `[[keys.remap]]` rules, each a key or a
//! combination made another, in the base layer or a named one, for every
//! window or a window rule's app ids; `[keys.layers]` names the shortcut
//! action that switches each named layer on and off.
//!
//! Keys are physical keys, named as a US keyboard names them (`a`,
//! `semicolon`, `CapsLock`, `F5`), whatever the layout: limen applies the
//! table to the key codes the keyboard sends, before the keymap (its
//! `input::remap` says why), so a rule stays on the same keys in every
//! layout, and the key a rule makes types what that key types in the
//! layout active then.
//!
//! Checked here, at install and at every load, whole:
//!
//! - no modifier key (Shift, Ctrl, Alt, Super, AltGr) and no Num Lock as
//!   a source or a target: they cannot even be named. Those are the
//!   keymap's (limen.toml's xkb options, `caps:escape`, `ctrl:nocaps`);
//! - no combination the session keeps ([`reserved_combo`]), as a source or
//!   a target (plain Escape may be a target: Caps Lock made Escape);
//! - no rule made of a combination that is one of the plugin's own proposed
//!   shortcuts (a remap never presses the plugin's own key);
//! - Escape and Return can be typed in every layer and for every app the
//!   table names, by their key or by a rule that makes them;
//! - at most [`MAX_REMAPS`] rules and [`MAX_LAYERS`] named layers, each
//!   switched by one of the plugin's own declared shortcuts; a key remapped
//!   twice in a layer for the same windows, or to itself, is refused.
//!
//! The approved table reaches the window manager from the shell as words
//! ([`wire`]); metator parses them back with [`parse_wire`], picks the
//! rules for the window that has focus and gives limen [`Rule`]s.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::Deserialize;

use super::keys::KeysPart;

/// How many rules a plugin may have, and how many named layers.
pub const MAX_REMAPS: usize = 64;
pub const MAX_LAYERS: usize = 4;
/// The layer that is on while the plugin runs.
pub const BASE: &str = "base";

/// victi-config's modifier bits (as `schema::metator::Modifiers` and the
/// protocol's remaps).
pub const SUPER: u8 = 1;
pub const CTRL: u8 = 2;
pub const ALT: u8 = 4;
pub const SHIFT: u8 = 8;

const MODIFIER_NAMES: [(&str, u8); 4] = [("Super", SUPER), ("Ctrl", CTRL), ("Alt", ALT), ("Shift", SHIFT)];

/// The keys a rule may name, with their Linux input event codes: the
/// positions of a US keyboard. No modifier key and no Num Lock.
pub const KEYS: &[(&str, u16)] = &[
    ("Escape", 1),
    ("1", 2),
    ("2", 3),
    ("3", 4),
    ("4", 5),
    ("5", 6),
    ("6", 7),
    ("7", 8),
    ("8", 9),
    ("9", 10),
    ("0", 11),
    ("minus", 12),
    ("equal", 13),
    ("BackSpace", 14),
    ("Tab", 15),
    ("q", 16),
    ("w", 17),
    ("e", 18),
    ("r", 19),
    ("t", 20),
    ("y", 21),
    ("u", 22),
    ("i", 23),
    ("o", 24),
    ("p", 25),
    ("bracketleft", 26),
    ("bracketright", 27),
    ("Return", 28),
    ("a", 30),
    ("s", 31),
    ("d", 32),
    ("f", 33),
    ("g", 34),
    ("h", 35),
    ("j", 36),
    ("k", 37),
    ("l", 38),
    ("semicolon", 39),
    ("apostrophe", 40),
    ("grave", 41),
    ("backslash", 43),
    ("z", 44),
    ("x", 45),
    ("c", 46),
    ("v", 47),
    ("b", 48),
    ("n", 49),
    ("m", 50),
    ("comma", 51),
    ("period", 52),
    ("slash", 53),
    ("KP_Multiply", 55),
    ("Space", 57),
    ("CapsLock", 58),
    ("F1", 59),
    ("F2", 60),
    ("F3", 61),
    ("F4", 62),
    ("F5", 63),
    ("F6", 64),
    ("F7", 65),
    ("F8", 66),
    ("F9", 67),
    ("F10", 68),
    ("ScrollLock", 70),
    ("KP_7", 71),
    ("KP_8", 72),
    ("KP_9", 73),
    ("KP_Subtract", 74),
    ("KP_4", 75),
    ("KP_5", 76),
    ("KP_6", 77),
    ("KP_Add", 78),
    ("KP_1", 79),
    ("KP_2", 80),
    ("KP_3", 81),
    ("KP_0", 82),
    ("KP_Decimal", 83),
    ("less", 86),
    ("F11", 87),
    ("F12", 88),
    ("KP_Enter", 96),
    ("KP_Divide", 98),
    ("Print", 99),
    ("Home", 102),
    ("Up", 103),
    ("Page_Up", 104),
    ("Left", 105),
    ("Right", 106),
    ("End", 107),
    ("Down", 108),
    ("Page_Down", 109),
    ("Insert", 110),
    ("Delete", 111),
    ("XF86AudioMute", 113),
    ("XF86AudioLowerVolume", 114),
    ("XF86AudioRaiseVolume", 115),
    ("Pause", 119),
    ("Menu", 127),
    ("XF86AudioNext", 163),
    ("XF86AudioPlay", 164),
    ("XF86AudioPrev", 165),
    ("F13", 183),
    ("F14", 184),
    ("F15", 185),
    ("F16", 186),
    ("F17", 187),
    ("F18", 188),
    ("F19", 189),
    ("F20", 190),
    ("F21", 191),
    ("F22", 192),
    ("F23", 193),
    ("F24", 194),
    ("XF86MonBrightnessDown", 224),
    ("XF86MonBrightnessUp", 225),
    ("XF86AudioMicMute", 248),
];

/// Key codes of a few keys the checks look at.
pub mod code {
    pub const ESCAPE: u16 = 1;
    pub const BACKSPACE: u16 = 14;
    pub const RETURN: u16 = 28;
    pub const L: u16 = 38;
    pub const F1: u16 = 59;
    pub const F10: u16 = 68;
    pub const F11: u16 = 87;
    pub const F12: u16 = 88;
    pub const SYSRQ: u16 = 99;
    pub const DELETE: u16 = 111;
}

/// A key with the modifiers held for it, on physical keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Combo {
    pub mods: u8,
    pub code: u16,
}

impl Combo {
    /// The key's name (`KEYS`).
    pub fn key_name(self) -> &'static str {
        KEYS.iter().find(|(_, c)| *c == self.code).map_or("?", |(n, _)| *n)
    }
}

impl fmt::Display for Combo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (name, bit) in MODIFIER_NAMES {
            if self.mods & bit != 0 {
                write!(f, "{name}+")?;
            }
        }
        f.write_str(self.key_name())
    }
}

impl std::str::FromStr for Combo {
    type Err = String;
    fn from_str(s: &str) -> Result<Combo, String> {
        let parts: Vec<&str> = s.split('+').map(str::trim).collect();
        let (key, mods) = parts.split_last().expect("split yields one part");
        let mut bits = 0;
        for m in mods {
            let (_, bit) = MODIFIER_NAMES
                .iter()
                .find(|(n, _)| n.eq_ignore_ascii_case(m))
                .ok_or_else(|| format!("\"{s}\": unknown modifier \"{m}\" (Super, Ctrl, Alt, Shift)"))?;
            if bits & bit != 0 {
                return Err(format!("\"{s}\": {m} twice"));
            }
            bits |= bit;
        }
        let code = KEYS
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(key))
            .map(|(_, c)| *c)
            .ok_or_else(|| {
                if MODIFIER_NAMES.iter().any(|(n, _)| n.eq_ignore_ascii_case(key))
                    || key.to_ascii_lowercase().contains("shift")
                    || key.to_ascii_lowercase().contains("control")
                    || key.to_ascii_lowercase().starts_with("alt")
                    || key.to_ascii_lowercase().starts_with("super")
                    || key.eq_ignore_ascii_case("NumLock")
                {
                    format!(
                        "\"{s}\": a modifier key is never remapped (that is the keymap's: limen.toml's xkb options)"
                    )
                } else {
                    format!("\"{s}\": unknown key \"{key}\" (keys are named as on a US keyboard: a, semicolon, CapsLock, F5, Left…)")
                }
            })?;
        Ok(Combo { mods: bits, code })
    }
}

/// Why `code` with `mods` held is a combination the session keeps, or
/// `None`: Escape with any modifier (the session menu, the way out of a
/// window that takes every key, the panic combination), Ctrl+Alt with F1
/// to F12 (virtual terminals), Delete or BackSpace (emergency
/// combinations), Alt+SysRq (the kernel's), Super+L (the lock).
pub fn reserved_combo(code: u16, mods: u8) -> Option<&'static str> {
    let ctrl_alt = mods & (CTRL | ALT) == CTRL | ALT;
    if code == code::ESCAPE && mods != 0 {
        return Some("Escape with modifiers always reaches the session");
    }
    if ctrl_alt && matches!(code, code::F1..=code::F10 | code::F11 | code::F12) {
        return Some("Ctrl+Alt+F1 to F12 switch virtual terminals");
    }
    if ctrl_alt && matches!(code, code::DELETE | code::BACKSPACE) {
        return Some("Ctrl+Alt+Delete and Ctrl+Alt+BackSpace are emergency combinations");
    }
    if code == code::SYSRQ && mods & ALT != 0 {
        return Some("Alt+Print is the kernel's emergency key (SysRq)");
    }
    if code == code::L && mods == SUPER {
        return Some("Super+L locks the session");
    }
    None
}

/// `[[keys.remap]]`: one rule.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Remap {
    /// For the windows whose app id this glob matches (a window rule's
    /// glob: `*` and `?`); empty: every window.
    #[serde(default)]
    pub app: String,
    /// The layer it belongs to: `base` (the default, on while the plugin
    /// runs) or one of `[keys.layers]`.
    #[serde(default = "base_layer")]
    pub layer: String,
    pub from: String,
    pub to: String,
}

fn base_layer() -> String {
    BASE.into()
}

/// One rule, parsed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compiled {
    /// Empty: every window.
    pub app: String,
    pub layer: String,
    pub from: Combo,
    pub to: Combo,
}

/// One rule as limen takes it: source key and modifiers, target key and
/// modifiers.
pub type Rule = [u32; 4];

impl Compiled {
    pub fn rule(&self) -> Rule {
        [
            u32::from(self.from.code),
            u32::from(self.from.mods),
            u32::from(self.to.code),
            u32::from(self.to.mods),
        ]
    }
}

/// Whether `app` is a glob a rule may carry: no space, no control
/// character, no slash pair (regular expressions are not taken), at most
/// 128 bytes.
fn app_ok(app: &str) -> bool {
    app.len() <= 128
        && !app
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == ',' || c == '>')
        && !(app.starts_with('/') && app.ends_with('/') && app.len() >= 2)
}

/// The rules of `keys`, parsed (no check beyond the parse).
pub fn compile(keys: &KeysPart) -> Result<Vec<Compiled>, String> {
    keys.remap
        .iter()
        .map(|r| {
            Ok(Compiled {
                app: r.app.clone(),
                layer: r.layer.clone(),
                from: r.from.parse().map_err(|e| format!("keys.remap: {e}"))?,
                to: r.to.parse().map_err(|e| format!("keys.remap: {e}"))?,
            })
        })
        .collect()
}

/// The rules in effect for one layer and one app (empty: windows no app
/// rule names): base for every window, then base for the app, then the
/// layer for every window, then the layer for the app, each later one
/// replacing an earlier one of the same source.
fn effective<'a>(rules: &'a [Compiled], layer: &str, app: &str) -> BTreeMap<Combo, &'a Compiled> {
    let mut out = BTreeMap::new();
    let mut steps = vec![(BASE, "")];
    if !app.is_empty() {
        steps.push((BASE, app));
    }
    if layer != BASE {
        steps.push((layer, ""));
        if !app.is_empty() {
            steps.push((layer, app));
        }
    }
    for (l, a) in steps {
        for r in rules.iter().filter(|r| r.layer == l && r.app == a) {
            out.insert(r.from, r);
        }
    }
    out
}

/// Whether the plain key `code` can be typed with the rules in effect: it
/// is not remapped as a plain key, or a rule makes it.
fn can_type(rules: &BTreeMap<Combo, &Compiled>, code: u16) -> bool {
    let plain = Combo { mods: 0, code };
    !rules.contains_key(&plain) || rules.values().any(|r| r.to == plain)
}

/// Every check of `[[keys.remap]]` and `[keys.layers]` with the grant.
pub fn validate(keys: &KeysPart, remap_keys: bool) -> Result<(), String> {
    match (keys.remap.is_empty(), remap_keys) {
        (false, false) => return Err("keys.remap: remapping keys needs permissions.remap_keys = true".into()),
        (true, true) => return Err("permissions.remap_keys: for a plugin with [[keys.remap]]".into()),
        _ => {}
    }
    if keys.remap.is_empty() && !keys.layers.is_empty() {
        return Err("keys.layers: layers of remaps, for a plugin with [[keys.remap]]".into());
    }
    if keys.remap.len() > MAX_REMAPS {
        return Err(format!("keys.remap: at most {MAX_REMAPS} rules"));
    }
    if keys.layers.len() > MAX_LAYERS {
        return Err(format!("keys.layers: at most {MAX_LAYERS} layers besides base"));
    }
    let mut switches = BTreeSet::new();
    for (layer, action) in &keys.layers {
        if layer == BASE || !super::keys::valid_name(layer) {
            return Err(format!(
                "keys.layers: \"{layer}\" is not a layer's name (lower-case letters, digits and '-'; not \"base\")"
            ));
        }
        if keys.action(action).is_none() {
            return Err(format!(
                "keys.layers.{layer}: \"{action}\" is not one of keys.actions (a layer is switched by the plugin's own shortcut)"
            ));
        }
        if keys.mode.as_ref().is_some_and(|m| m.action == *action) {
            return Err(format!(
                "keys.layers.{layer}: \"{action}\" starts the keyboard mode; a layer has a shortcut of its own"
            ));
        }
        if !switches.insert(action.as_str()) {
            return Err(format!("keys.layers: \"{action}\" switches two layers"));
        }
    }
    let rules = compile(keys)?;
    let own: Vec<Combo> = keys
        .actions
        .iter()
        .filter_map(|a| a.chord.as_deref())
        .filter_map(|c| c.parse::<crate::Chord>().ok())
        .filter_map(|c| chord_combo(&c))
        .collect();
    let mut seen = BTreeSet::new();
    let mut apps = BTreeSet::new();
    for (r, raw) in rules.iter().zip(&keys.remap) {
        if r.layer != BASE && !keys.layers.contains_key(&r.layer) {
            return Err(format!(
                "keys.remap: \"{}\" is not a layer of keys.layers (or \"base\")",
                r.layer
            ));
        }
        if !app_ok(&r.app) {
            return Err(format!(
                "keys.remap: \"{}\" is not an app id's glob (no spaces, no regular expression, at most 128)",
                r.app
            ));
        }
        for (what, c) in [("from", r.from), ("to", r.to)] {
            if let Some(why) = reserved_combo(c.code, c.mods) {
                return Err(format!("keys.remap: {what} \"{c}\": kept by the session: {why}"));
            }
        }
        if r.from.code == code::ESCAPE {
            return Err(
                "keys.remap: Escape always reaches the session; it is never remapped (it may be what a key becomes)"
                    .into(),
            );
        }
        if r.from == r.to {
            return Err(format!("keys.remap: \"{}\" is remapped to itself", raw.from));
        }
        if own.contains(&r.to) {
            return Err(format!(
                "keys.remap: \"{}\" makes \"{}\", one of the plugin's own shortcuts",
                raw.from, raw.to
            ));
        }
        if !seen.insert((r.app.as_str(), r.layer.as_str(), r.from)) {
            return Err(format!(
                "keys.remap: \"{}\" is remapped twice in layer \"{}\"{}",
                r.from,
                r.layer,
                if r.app.is_empty() {
                    String::new()
                } else {
                    format!(" for {}", r.app)
                }
            ));
        }
        apps.insert(r.app.as_str());
    }
    apps.insert("");
    let layers: Vec<&str> = std::iter::once(BASE)
        .chain(keys.layers.keys().map(String::as_str))
        .collect();
    for layer in &layers {
        for app in &apps {
            let eff = effective(&rules, layer, app);
            for (code, name) in [(code::ESCAPE, "Escape"), (code::RETURN, "Return")] {
                if !can_type(&eff, code) {
                    return Err(format!(
                        "keys.remap: in layer \"{layer}\"{} no key types {name}: a table always leaves a way to Escape and Return",
                        if app.is_empty() {
                            String::new()
                        } else {
                            format!(" for {app}")
                        }
                    ));
                }
            }
        }
    }
    Ok(())
}

/// A chord of the window manager's as a combination of physical keys (a
/// letter's chord is its key on a US keyboard), if it names one of
/// [`KEYS`].
pub fn chord_combo(c: &crate::Chord) -> Option<Combo> {
    let mut mods = 0;
    for (bit, has) in [
        (SUPER, c.modifiers.has_super()),
        (CTRL, c.modifiers.has_ctrl()),
        (ALT, c.modifiers.has_alt()),
        (SHIFT, c.modifiers.has_shift()),
    ] {
        if has {
            mods |= bit;
        }
    }
    let code = KEYS.iter().find(|(n, _)| n.eq_ignore_ascii_case(&c.key))?.1;
    Some(Combo { mods, code })
}

/// The consent's words for remap tables.
pub fn words(keys: &KeysPart) -> String {
    let apps: BTreeSet<&str> = keys.remap.iter().map(|r| r.app.as_str()).collect();
    let whom = if apps.contains("") {
        "in every window".to_owned()
    } else {
        format!("in the windows of {}", apps.into_iter().collect::<Vec<_>>().join(", "))
    };
    let layers = if keys.layers.is_empty() {
        String::new()
    } else {
        format!(
            ", with {} more layer{} its shortcuts switch",
            keys.layers.len(),
            if keys.layers.len() == 1 { "" } else { "s" }
        )
    };
    format!(
        "CHANGES WHAT KEYS DO: {} key{} remapped {whom}{layers}; never at the lock screen or in a password dialog; turn it off in Settings, Keyboard, or with {} for the session",
        keys.remap.len(),
        if keys.remap.len() == 1 { "" } else { "s" },
        super::keys::PANIC
    )
}

/// The approval's lines for remap tables: every rule and layer switch, so
/// a changed table asks again.
pub fn lines(keys: &KeysPart) -> Vec<String> {
    let mut out: Vec<String> = keys
        .remap
        .iter()
        .map(|r| {
            format!(
                "remap {} {} {} {}",
                r.layer,
                if r.app.is_empty() { "*" } else { &r.app },
                r.from,
                r.to
            )
        })
        .collect();
    out.extend(keys.layers.iter().map(|(l, a)| format!("remap-layer {l} {a}")));
    out
}

/// One plugin's tables as the shell sends them to the window manager.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    pub plugin: String,
    /// The glob of the app ids it is for; `*` for every window.
    pub app: String,
    pub layer: String,
    /// The shortcut action that switches the layer (none for base).
    pub action: Option<String>,
    pub rules: Vec<(Combo, Combo)>,
}

/// The words a plugin's approved tables are sent to the window manager
/// as (`plugin-remaps`, metator's docs/ipc.md): one group of four words per
/// layer and app, `PLUGIN APP LAYER[@ACTION] FROM>TO,FROM>TO…`.
pub fn wire(plugin: &str, keys: &KeysPart) -> Result<Vec<String>, String> {
    let rules = compile(keys)?;
    let mut groups: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    for r in &rules {
        groups
            .entry((r.layer.clone(), r.app.clone()))
            .or_default()
            .push(format!("{}>{}", r.from, r.to));
    }
    let mut out = Vec::new();
    for ((layer, app), rules) in groups {
        out.push(plugin.to_owned());
        out.push(if app.is_empty() { "*".into() } else { app });
        out.push(match keys.layers.get(&layer) {
            Some(action) => format!("{layer}@{action}"),
            None => layer,
        });
        out.push(rules.join(","));
    }
    Ok(out)
}

/// What [`wire`] made, read back (metator's side), checked again: the
/// rules' keys and combinations, no reserved one, a plugin's id and
/// names.
pub fn parse_wire(words: &[String]) -> Result<Vec<Table>, String> {
    if !words.len().is_multiple_of(4) {
        return Err("usage: plugin-remaps [PLUGIN APP LAYER[@ACTION] FROM>TO,…]…".into());
    }
    let mut out = Vec::new();
    let mut total = 0;
    for g in words.chunks(4) {
        let (plugin, app, layer, rules) = (&g[0], &g[1], &g[2], &g[3]);
        if plugin.is_empty()
            || plugin.len() > 128
            || !plugin
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
        {
            return Err(format!("plugin-remaps: \"{plugin}\" is not a plugin's id"));
        }
        if !(app == "*" || app_ok(app)) {
            return Err(format!("plugin-remaps: \"{app}\" is not an app id's glob"));
        }
        let (layer, action) = match layer.split_once('@') {
            Some((l, a)) => (l.to_owned(), Some(a.to_owned())),
            None => (layer.clone(), None),
        };
        if !super::keys::valid_name(&layer)
            || action.as_deref().is_some_and(|a| !super::keys::valid_name(a))
            || (layer == BASE) != action.is_none()
        {
            return Err(format!("plugin-remaps: \"{}\" is not a layer", g[2]));
        }
        let mut list = Vec::new();
        for pair in rules.split(',') {
            let (from, to) = pair
                .split_once('>')
                .ok_or_else(|| format!("plugin-remaps: \"{pair}\" is not FROM>TO"))?;
            let (from, to): (Combo, Combo) = (from.parse()?, to.parse()?);
            if reserved_combo(from.code, from.mods).is_some()
                || reserved_combo(to.code, to.mods).is_some()
                || from.code == code::ESCAPE
            {
                return Err(format!(
                    "plugin-remaps: \"{pair}\" takes or makes a combination the session keeps"
                ));
            }
            list.push((from, to));
        }
        total += list.len();
        if list.len() > MAX_REMAPS || total > 8 * MAX_REMAPS {
            return Err("plugin-remaps: too many rules".into());
        }
        out.push(Table {
            plugin: plugin.clone(),
            app: app.clone(),
            layer,
            action,
            rules: list,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_physical_names_and_modifiers_cannot_be_named() {
        let c: Combo = "Ctrl+h".parse().unwrap();
        assert_eq!((c.mods, c.code), (CTRL, 35));
        assert_eq!(c.to_string(), "Ctrl+h");
        let c: Combo = "capslock".parse().unwrap();
        assert_eq!(c.code, 58);
        assert_eq!(c.to_string(), "CapsLock");
        for bad in [
            "Shift_L",
            "Control_R",
            "Alt_R",
            "Super_L",
            "NumLock",
            "Ctrl",
            "Hyper+a",
            "a+b",
            "Ctrl+Ctrl+a",
        ] {
            assert!(bad.parse::<Combo>().is_err(), "{bad}");
        }
        assert!(
            "Shift_L"
                .parse::<Combo>()
                .unwrap_err()
                .contains("modifier key is never remapped")
        );
        // Every name is unique and no code twice.
        let names: BTreeSet<String> = KEYS.iter().map(|(n, _)| n.to_ascii_lowercase()).collect();
        let codes: BTreeSet<u16> = KEYS.iter().map(|(_, c)| *c).collect();
        assert_eq!(names.len(), KEYS.len());
        assert_eq!(codes.len(), KEYS.len());
    }

    #[test]
    fn the_session_s_combinations_are_reserved() {
        assert!(reserved_combo(code::ESCAPE, CTRL | ALT | SHIFT).is_some());
        assert!(reserved_combo(code::ESCAPE, SHIFT).is_some());
        assert!(reserved_combo(code::ESCAPE, 0).is_none());
        assert!(reserved_combo(code::F1, CTRL | ALT).is_some());
        assert!(reserved_combo(code::F12, CTRL | ALT | SHIFT).is_some());
        assert!(reserved_combo(code::F1, CTRL).is_none());
        assert!(reserved_combo(code::DELETE, CTRL | ALT).is_some());
        assert!(reserved_combo(code::BACKSPACE, CTRL | ALT).is_some());
        assert!(reserved_combo(code::SYSRQ, ALT).is_some());
        assert!(reserved_combo(code::L, SUPER).is_some());
        assert!(reserved_combo(code::L, SUPER | SHIFT).is_none());
    }

    #[test]
    fn the_wire_reads_back() {
        let keys: KeysPart = toml::from_str(
            r#"
            [[actions]]
            name = "nav"
            label = "Navigation layer"
            chord = "Super+N"
            [layers]
            nav = "nav"
            [[remap]]
            from = "CapsLock"
            to = "Escape"
            [[remap]]
            from = "Ctrl+h"
            to = "BackSpace"
            [[remap]]
            layer = "nav"
            from = "h"
            to = "Left"
            [[remap]]
            app = "org.example.*"
            from = "F1"
            to = "Ctrl+Tab"
            "#,
        )
        .unwrap();
        validate(&keys, true).unwrap();
        let words = wire("org.example.p", &keys).unwrap();
        assert_eq!(
            words,
            [
                "org.example.p",
                "*",
                "base",
                "CapsLock>Escape,Ctrl+h>BackSpace",
                "org.example.p",
                "org.example.*",
                "base",
                "F1>Ctrl+Tab",
                "org.example.p",
                "*",
                "nav@nav",
                "h>Left",
            ]
        );
        let tables = parse_wire(&words).unwrap();
        assert_eq!(tables.len(), 3);
        assert_eq!(tables[2].action.as_deref(), Some("nav"));
        assert_eq!(tables[0].rules[1].0, Combo { mods: CTRL, code: 35 });
        // Reserved or malformed words are refused whole.
        for bad in [
            vec!["p", "*", "base", "Ctrl+Alt+Delete>a"],
            vec!["p", "*", "base", "a>Shift+Escape"],
            vec!["p", "*", "base", "Escape>a"],
            vec!["p", "*", "nav", "a>b"],
            vec!["p", "*", "base@x", "a>b"],
            vec!["p/x", "*", "base", "a>b"],
            vec!["p", "a b", "base", "a>b"],
            vec!["p", "*", "base"],
        ] {
            let w: Vec<String> = bad.iter().map(|s| (*s).to_owned()).collect();
            assert!(parse_wire(&w).is_err(), "{bad:?}");
        }
    }
}
