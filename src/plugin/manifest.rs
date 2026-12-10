//! `plugin.toml`: what a plugin is (victi-session's docs/plugins.md, §3).

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use crate::look::manifest::{valid_id, valid_inner_path};
use crate::look::version::{Range, Version};
use crate::options::{self, Schema};

/// The kind of a plugin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// Additions to the shell: an indicator, a popup, a widget, search.
    Shell,
    /// Logic without an interface.
    Automation,
    /// A window layout for metator.
    Layout,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Shell => "shell",
            Kind::Automation => "automation",
            Kind::Layout => "layout",
        }
    }

    /// As Settings says it.
    pub fn label(self) -> &'static str {
        match self {
            Kind::Shell => "Shell addition",
            Kind::Automation => "Automation",
            Kind::Layout => "Window layout",
        }
    }
}

/// What a shell part shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Provide {
    Indicator,
    Applet,
    Widget,
    Search,
}

impl Provide {
    pub fn name(self) -> &'static str {
        match self {
            Provide::Indicator => "indicator",
            Provide::Applet => "applet",
            Provide::Widget => "widget",
            Provide::Search => "search",
        }
    }
}

/// `[plugin]`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Meta {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub licence: String,
    #[serde(default)]
    pub description: String,
    pub kind: Kind,
    #[serde(default = "default_icon")]
    pub icon: String,
}

fn default_icon() -> String {
    "squares-four".into()
}

/// `[requires]`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Requires {
    pub api: u32,
    #[serde(default)]
    pub victide: Option<String>,
}

/// `[shell] search`.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SearchSpec {
    #[serde(default)]
    pub prefix: String,
    #[serde(default)]
    pub why: String,
}

/// `[shell]`: logic in a host process of its own.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShellPart {
    pub main: String,
    #[serde(default)]
    pub provides: Vec<Provide>,
    /// Seconds: the fastest timer it sets (at least 1).
    #[serde(default = "default_timer")]
    pub timer: f64,
    #[serde(default)]
    pub search: SearchSpec,
}

fn default_timer() -> f64 {
    60.0
}

impl ShellPart {
    pub fn provides(&self, p: Provide) -> bool {
        self.provides.contains(&p)
    }
}

/// `[metator]`: scripts metator loads.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MetatorPart {
    pub scripts: Vec<String>,
}

/// System state a plugin may read, each a permission of its own.
pub const READ: [(&str, &str); 10] = [
    ("windows", "reads the open windows: their titles and programs"),
    ("outputs", "reads the monitors"),
    ("workspaces", "reads the workspaces"),
    ("battery", "reads the battery's charge"),
    ("volume", "reads the sound volume"),
    ("network", "reads the network connection"),
    ("media", "reads what plays"),
    ("notifications", "reads your notifications"),
    (
        "load",
        "reads the processor's, memory's and disks' use and temperatures",
    ),
    ("layout", "reads the keyboard layout"),
];

/// System state a plugin may change, each a permission of its own.
pub const CONTROL: [(&str, &str); 6] = [
    ("windows", "focuses, closes and moves windows"),
    ("workspaces", "switches workspaces"),
    ("volume", "changes the sound volume"),
    ("media", "plays, pauses and skips what plays"),
    ("notifications", "turns do not disturb on and off"),
    ("night-light", "turns the night light on and off"),
];

/// What a metator part may do beyond layouts, rules and hooks.
pub const WM: [(&str, &str); 3] = [
    (
        "control",
        "moves, focuses, closes and resizes windows and switches layouts",
    ),
    ("bindings", "adds key bindings and actions"),
    ("spawn", "starts the programs it lists"),
];

/// `[permissions]`.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Permissions {
    #[serde(default)]
    pub network: Vec<String>,
    #[serde(default)]
    pub run: Vec<String>,
    #[serde(default)]
    pub read: Vec<String>,
    #[serde(default)]
    pub control: Vec<String>,
    #[serde(default)]
    pub clipboard_history: bool,
    #[serde(default)]
    pub clipboard_write: bool,
    #[serde(default)]
    pub notify: bool,
    /// Arrange the shell: hide, move and add items of the look's places
    /// (`victi.arrange`, crate::arrange).
    #[serde(default)]
    pub arrange: bool,
    #[serde(default)]
    pub wm: Vec<String>,
    /// A keyboard mode for a moment (`[keys.mode]`, keys.rs).
    #[serde(default)]
    pub keyboard_mode: bool,
    /// Remap tables (`[[keys.remap]]`, remap.rs), applied by the compositor.
    #[serde(default)]
    pub remap_keys: bool,
    /// Live pictures of windows in its popup, as opaque handles
    /// (`kit.thumbnail{window = ID}`): drawn by the shell, never given to
    /// the plugin.
    #[serde(default)]
    pub window_thumbnails: bool,
    /// Gives the compositor effect shaders (`[effects]`, `crate::fx`).
    #[serde(default)]
    pub window_effects: bool,
    /// One line for each permission, by its name (`network`, `run`, `read`…).
    #[serde(default)]
    pub why: BTreeMap<String, String>,
    /// The manifest's `[keys]`, copied here so the consent and the
    /// approvals say its shortcuts too (`Manifest::parse`).
    #[serde(skip)]
    pub keys: super::keys::KeysPart,
}

/// The names `[permissions.why]` may have.
pub const WHY_KEYS: [&str; 14] = [
    "network",
    "run",
    "read",
    "control",
    "clipboard_history",
    "clipboard_write",
    "notify",
    "arrange",
    "wm",
    "keys",
    "keyboard_mode",
    "remap_keys",
    "window_thumbnails",
    "window_effects",
];

/// A window thumbnail's longest side, in pixels.
pub const THUMBNAIL_SIDE: u32 = 320;
/// The most pictures of one window a second.
pub const THUMBNAIL_RATE: u32 = 4;
/// The most thumbnails one popup shows.
pub const MAX_THUMBNAILS: usize = 8;

/// The window thumbnails' permission, as the consent says it.
pub const THUMBNAILS_WORDS: &str = "SHOWS LIVE PICTURES OF YOUR WINDOWS in its popup: small (320 pixels at most, 4 a second, only while its popup is open); it can place them but never read them; never of the lock screen, a password, polkit or secret prompt, a portal picker or a window marked secret (Settings, Window rules), which show a blank plate with the app's icon";

impl Permissions {
    /// One line per thing granted, stable: what approvals keep and compare.
    pub fn lines(&self) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        out.extend(self.network.iter().map(|h| format!("network {h}")));
        out.extend(self.run.iter().map(|p| format!("run {p}")));
        out.extend(self.read.iter().map(|r| format!("read {r}")));
        out.extend(self.control.iter().map(|c| format!("control {c}")));
        out.extend(self.wm.iter().map(|w| format!("wm {w}")));
        if self.clipboard_history {
            out.insert("clipboard-history".into());
        }
        if self.clipboard_write {
            out.insert("clipboard-write".into());
        }
        if self.notify {
            out.insert("notify".into());
        }
        if self.keyboard_mode {
            out.insert("keyboard-mode".into());
        }
        for a in &self.keys.actions {
            out.insert(format!("key {} {}", a.name, a.chord.as_deref().unwrap_or("-")));
        }
        if self.remap_keys {
            out.insert("remap-keys".into());
            out.extend(super::remap::lines(&self.keys));
        }
        if self.window_thumbnails {
            out.insert("window-thumbnails".into());
        }
        if self.window_effects {
            out.insert("window-effects".into());
        }
        if self.arrange {
            out.insert("arrange".into());
        }
        out
    }

    /// Said for a person, one line each, with its `why`: (line, why).
    pub fn describe(&self) -> Vec<(String, String)> {
        let why = |k: &str| self.why.get(k).cloned().unwrap_or_default();
        let mut out = Vec::new();
        if !self.network.is_empty() {
            out.push((
                format!("reaches the network: {}", self.network.join(", ")),
                why("network"),
            ));
        }
        for p in &self.run {
            out.push((format!("runs the program {p}"), why("run")));
        }
        for r in &self.read {
            let w = READ.iter().find(|(n, _)| n == r).map_or(r.as_str(), |(_, w)| w);
            out.push((w.to_owned(), why("read")));
        }
        for c in &self.control {
            let w = CONTROL.iter().find(|(n, _)| n == c).map_or(c.as_str(), |(_, w)| w);
            out.push((w.to_owned(), why("control")));
        }
        for x in &self.wm {
            let w = WM.iter().find(|(n, _)| n == x).map_or(x.as_str(), |(_, w)| w);
            out.push((w.to_owned(), why("wm")));
        }
        if self.clipboard_history {
            out.push((CLIPBOARD_HISTORY_WORDS.to_owned(), why("clipboard_history")));
        }
        if self.clipboard_write {
            out.push(("puts text on the clipboard".to_owned(), why("clipboard_write")));
        }
        if self.notify {
            out.push(("shows notifications".to_owned(), why("notify")));
        }
        if let Some(w) = super::keys::shortcut_words(&self.keys) {
            out.push((w, why("keys")));
        }
        if let (true, Some(m)) = (self.keyboard_mode, &self.keys.mode) {
            out.push((super::keys::mode_words(m), why("keyboard_mode")));
        }
        if self.remap_keys {
            out.push((super::remap::words(&self.keys), why("remap_keys")));
        }
        if self.window_thumbnails {
            out.push((THUMBNAILS_WORDS.to_owned(), why("window_thumbnails")));
        }
        if self.window_effects {
            out.push((
                "changes how windows open, close and move (shaders the compositor draws them with)".to_owned(),
                why("window_effects"),
            ));
        }
        if self.arrange {
            out.push((ARRANGE_WORDS.to_owned(), why("arrange")));
        }
        out
    }

    pub fn is_empty(&self) -> bool {
        self.lines().is_empty()
    }
}

/// The clipboard history's permission, said loudly.
pub const CLIPBOARD_HISTORY_WORDS: &str =
    "CAN READ EVERYTHING YOU COPY while VictiDE keeps it (the clipboard history), passwords marked secret excepted";

/// Arranging the shell, said loudly.
pub const ARRANGE_WORDS: &str = "CAN HIDE, MOVE AND ADD THINGS IN YOUR PANEL AND MENUS (never the recording or screen-reading indicators, nor Lock); what it changes is undone when it is turned off, and your own arrangement always wins";

/// The whole of `plugin.toml`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub plugin: Meta,
    pub requires: Requires,
    pub shell: Option<ShellPart>,
    pub metator: Option<MetatorPart>,
    #[serde(default)]
    pub permissions: Permissions,
    #[serde(default)]
    pub options: Schema,
    #[serde(default)]
    pub keys: super::keys::KeysPart,
    /// `[effects.HOOK]`, with the `window_effects` permission (`crate::fx`).
    #[serde(default)]
    pub effects: BTreeMap<String, crate::fx::Declared>,
}

/// Whether `host` may be listed under `network`: a host name of lower-case
/// labels, or `*.` and one with at least two labels.
pub fn valid_host(host: &str) -> bool {
    let name = host.strip_prefix("*.").unwrap_or(host);
    let labels: Vec<&str> = name.split('.').collect();
    !name.is_empty()
        && name.len() <= 253
        && (labels.len() >= 2 || !host.starts_with("*."))
        && labels.iter().all(|l| {
            !l.is_empty()
                && l.len() <= 63
                && l.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                && !l.starts_with('-')
                && !l.ends_with('-')
        })
        && labels.last().is_some_and(|l| !l.bytes().all(|b| b.is_ascii_digit()))
}

/// Whether `host` (of a URL) is one `list` allows.
pub fn host_allowed(list: &[String], host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    list.iter().any(|h| match h.strip_prefix("*.") {
        Some(base) => host.ends_with(&format!(".{base}")),
        None => *h == host,
    })
}

/// A character that changes the order text is shown in, or shows nothing:
/// the bidirectional embeddings, overrides and isolates, the marks, the
/// zero-width ones, the soft hyphen, the word joiner and its kind, the
/// byte-order mark. In a name a person reads before they consent, it would
/// make the text say something other than what it is.
pub fn hidden_char(c: char) -> bool {
    matches!(c,
        '\u{00AD}' | '\u{061C}' | '\u{180E}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}'
        | '\u{2060}'..='\u{2069}' | '\u{FEFF}' | '\u{FFF9}'..='\u{FFFB}')
}

/// Whether `prog` may be listed under `run`: a program's name, not a path
/// and not an interpreter.
pub fn valid_program(prog: &str) -> Result<(), String> {
    if prog.is_empty()
        || prog.len() > 64
        || !prog
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'+'))
        || prog.starts_with('.')
    {
        return Err(format!(
            "\"{prog}\" is not a program's name (a name found on PATH, not a path)"
        ));
    }
    if crate::look::scan::INTERPRETERS.contains(&prog)
        || matches!(
            prog,
            "env" | "xargs" | "sudo" | "doas" | "pkexec" | "su" | "busybox" | "systemd-run" | "flatpak-spawn"
        )
    {
        return Err(format!("\"{prog}\" runs other programs: a plugin may not run it"));
    }
    Ok(())
}

impl Manifest {
    pub fn parse(text: &str) -> Result<Manifest, String> {
        let mut m: Manifest = toml::from_str(text).map_err(|e| format!("plugin.toml: {}", e.message()))?;
        m.permissions.keys = m.keys.clone();
        m.validate()?;
        Ok(m)
    }

    pub fn id(&self) -> &str {
        &self.plugin.id
    }

    pub fn version(&self) -> Version {
        Version::parse(&self.plugin.version, false).unwrap_or(Version(0, 0, 0))
    }

    /// Why this VictiDE cannot run it, or `None`.
    pub fn unmet(&self, victide: Version) -> Option<String> {
        if self.requires.api > super::API {
            return Some(format!(
                "needs plugin API {}; this VictiDE has {}",
                self.requires.api,
                super::API
            ));
        }
        if let Some(r) = self.requires.victide.as_deref().and_then(|r| Range::parse(r).ok())
            && !r.holds(victide)
        {
            return Some(match r.lowest() {
                Some(v) if v > victide => format!("needs VictiDE {v} or newer"),
                _ => format!(
                    "was made for VictiDE {} and needs a newer version of it to run with VictiDE {victide}",
                    self.requires.victide.as_deref().unwrap_or("")
                ),
            });
        }
        None
    }

    /// The Luau files the manifest names, with what names them.
    pub fn named_files(&self) -> Vec<(String, &str)> {
        let mut v = Vec::new();
        if let Some(sh) = &self.shell {
            v.push(("shell.main".to_owned(), sh.main.as_str()));
        }
        if let Some(m) = &self.metator {
            for s in &m.scripts {
                v.push(("metator.scripts".to_owned(), s.as_str()));
            }
        }
        v
    }

    /// Every check that needs only the manifest.
    pub fn validate(&self) -> Result<(), String> {
        let m = &self.plugin;
        if !valid_id(&m.id) {
            return Err(format!(
                "plugin.id \"{}\": use lower-case letters, digits and '-' in dot-separated parts (org.example.weather), at most 64 bytes",
                m.id
            ));
        }
        if m.name.trim().is_empty() || m.name.chars().count() > 80 || m.name.chars().any(char::is_control) {
            return Err("plugin.name must be 1 to 80 characters with no control characters".into());
        }
        // What the consent shows is what is read: no character that turns
        // the text round or hides in it.
        for (what, text) in [
            ("plugin.name", &m.name),
            ("plugin.author", &m.author),
            ("plugin.description", &m.description),
            ("plugin.licence", &m.licence),
        ] {
            if let Some(c) = text.chars().find(|c| hidden_char(*c)) {
                return Err(format!(
                    "{what}: the character U+{:04X} turns text round or hides in it; it is not shown in a consent",
                    c as u32
                ));
            }
        }
        Version::parse(&m.version, false).map_err(|e| format!("plugin.version: {e}"))?;
        if m.description.len() > 4096 || m.author.len() > 200 || m.licence.len() > 200 {
            return Err("plugin.description, author or licence is too long".into());
        }
        if !super::icons::known(&m.icon) {
            return Err(format!("plugin.icon: \"{}\" is not one of the kit's icons", m.icon));
        }
        if self.requires.api == 0 {
            return Err("requires.api: the plugin API level it is written against, from 1".into());
        }
        if let Some(r) = &self.requires.victide {
            Range::parse(r).map_err(|e| format!("requires.victide: {e}"))?;
        }
        for (what, p) in self.named_files() {
            if !valid_inner_path(p) {
                return Err(format!(
                    "{what}: \"{p}\" must be a path inside the plugin (relative, no '..')"
                ));
            }
            if !p.ends_with(".luau") {
                return Err(format!("{what}: \"{p}\" is not a Luau file (.luau)"));
            }
        }
        if let Some(sh) = &self.shell {
            if !(1.0..=86400.0).contains(&sh.timer) {
                return Err(format!(
                    "shell.timer: the fastest timer in seconds, 1 to 86400, found {}",
                    sh.timer
                ));
            }
            let mut seen = BTreeSet::new();
            for p in &sh.provides {
                if !seen.insert(*p) {
                    return Err(format!("shell.provides: \"{}\" is listed twice", p.name()));
                }
            }
            if sh.provides(Provide::Applet) && !sh.provides(Provide::Indicator) {
                return Err("shell.provides: an applet opens from its indicator: provide \"indicator\" too".into());
            }
            if sh.search != SearchSpec::default() && !sh.provides(Provide::Search) {
                return Err("shell.search: provide \"search\" too".into());
            }
            if sh.search.prefix.chars().count() > 16 || sh.search.prefix.chars().any(char::is_control) {
                return Err("shell.search.prefix: at most 16 characters".into());
            }
        }
        if let Some(mt) = &self.metator
            && (mt.scripts.is_empty() || mt.scripts.len() > 16)
        {
            return Err("metator.scripts: 1 to 16 files".into());
        }
        let shows = self.shell.as_ref().is_some_and(|s| !s.provides.is_empty());
        match m.kind {
            Kind::Shell if !shows => {
                return Err(
                    "a shell plugin has a [shell] that provides an indicator, an applet, a widget or search".into(),
                );
            }
            Kind::Layout if self.metator.is_none() => {
                return Err("a layout plugin has a [metator] with its scripts".into());
            }
            Kind::Automation if shows => {
                return Err("an automation shows nothing: make it kind = \"shell\"".into());
            }
            Kind::Automation if self.shell.is_none() && self.metator.is_none() => {
                return Err("an automation has a [metator] or a [shell] part".into());
            }
            _ => {}
        }
        self.validate_permissions()?;
        options::validate(&self.options)?;
        if !self.effects.is_empty() && !self.permissions.window_effects {
            return Err("[effects] needs the permission window_effects = true".into());
        }
        crate::fx::check_all(
            &self.effects,
            &|p| {
                if crate::look::manifest::valid_inner_path(p) {
                    Ok(())
                } else {
                    Err(format!(
                        "the shader: \"{p}\" must be a path inside the plugin (relative, no '..')"
                    ))
                }
            },
            &|key| self.options.get(key).map(|o| crate::fx::numeric(o.kind)),
        )?;
        Ok(())
    }

    fn validate_permissions(&self) -> Result<(), String> {
        let p = &self.permissions;
        if p.network.len() > 16 || p.run.len() > 16 {
            return Err("permissions: at most 16 hosts and 16 programs".into());
        }
        for h in &p.network {
            if !valid_host(h) {
                return Err(format!(
                    "permissions.network: \"{h}\" is not a host name (api.example.org, or *.example.org)"
                ));
            }
        }
        for prog in &p.run {
            valid_program(prog).map_err(|e| format!("permissions.run: {e}"))?;
        }
        let check = |list: &[String], known: &[(&str, &str)], what: &str| -> Result<(), String> {
            let mut seen = BTreeSet::new();
            for x in list {
                if !known.iter().any(|(n, _)| n == x) {
                    return Err(format!(
                        "permissions.{what}: \"{x}\" is not one of {}",
                        known.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", ")
                    ));
                }
                if !seen.insert(x) {
                    return Err(format!("permissions.{what}: \"{x}\" is listed twice"));
                }
            }
            Ok(())
        };
        check(&p.read, &READ, "read")?;
        check(&p.control, &CONTROL, "control")?;
        check(&p.wm, &WM, "wm")?;
        if !p.wm.is_empty() && self.metator.is_none() {
            return Err("permissions.wm: for a plugin with a [metator] part".into());
        }
        if p.wm.iter().any(|w| w == "spawn") && p.run.is_empty() {
            return Err("permissions.wm: \"spawn\" starts the programs of permissions.run: list them".into());
        }
        let needs_host = !p.network.is_empty()
            || !p.read.is_empty()
            || !p.control.is_empty()
            || p.clipboard_history
            || p.clipboard_write
            || p.notify
            || p.window_thumbnails
            || !self.keys.is_empty();
        if needs_host && self.shell.is_none() {
            return Err(
                "permissions: network, read, control, clipboard, notify, thumbnails and keys are for a plugin with a [shell] part"
                    .into(),
            );
        }
        if p.window_thumbnails {
            if !self.shell.as_ref().is_some_and(|s| s.provides(Provide::Applet)) {
                return Err(
                    "permissions.window_thumbnails: thumbnails are shown in its popup: provide \"applet\"".into(),
                );
            }
            if !p.read.iter().any(|r| r == "windows") {
                return Err(
                    "permissions.window_thumbnails: a thumbnail names a window it reads: add read = [\"windows\"]"
                        .into(),
                );
            }
        }
        self.keys.validate(p.keyboard_mode, p.remap_keys)?;
        if !p.run.is_empty() && self.shell.is_none() && !p.wm.iter().any(|w| w == "spawn") {
            return Err("permissions.run: for a [shell] part, or a [metator] part with wm = [\"spawn\"]".into());
        }
        for (k, w) in &p.why {
            if !WHY_KEYS.contains(&k.as_str()) {
                return Err(format!(
                    "permissions.why.{k}: not a permission (one of {})",
                    WHY_KEYS.join(", ")
                ));
            }
            if w.chars().count() > 200 || w.chars().any(|c| c.is_control() || hidden_char(c)) {
                return Err(format!(
                    "permissions.why.{k}: one line of at most 200 characters, none that turns text round or hides in it"
                ));
            }
        }
        Ok(())
    }
}
