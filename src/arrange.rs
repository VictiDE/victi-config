//! Named places and items: point edits of a look's shell without touching its
//! code (victi-session's docs/looks.md, "Places and items").
//!
//! A shell part declares its **places** (ordered containers: the bar's start,
//! centre and end, the application menu's footer, the tray, the session
//! menu's row…) and its **items** (the named things in them: the clock, the
//! pager, each indicator, each of the session menu's buttons…) in a small
//! table, `places.toml`. VictiDE's own scenes ship one (the shell's
//! scenes' folder); a `parts` look ships one for the parts it replaces.
//!
//! What is shown where comes from layers, lowest first:
//!
//! 1. the table's defaults (each place's `default` list);
//! 2. the look's own default arrangement (a derived look's `[arrangement]`);
//! 3. each plugin granted "arrange the shell", in the order the plugins were
//!    enabled ([`Layer`]): its changes last while it runs and go with it;
//! 4. the person's arrangement (`[look.arrangement.ID]` of victi.toml,
//!    [`Arrangement`]): an item the person placed or hid is theirs, and no
//!    plugin moves it.
//!
//! [`resolve`] works the layers out; scenes are told the result as data
//! ([`scene_lines`]): `text arrange.PLACE` (the ids shown there, in order)
//! and `fact arr.ITEM` (where a declared item is: 100 × its place's index
//! among the part's places + its position, or -1). Nothing in a scene is
//! patched.
//!
//! Some items the security model relies on are VictiDE's to protect
//! ([`PROTECTED`]): no table can declare them hideable, no plugin moves or
//! hides them, and the privacy indicators are never hidden at all.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// The format of `places.toml` this VictiDE reads.
pub const FORMAT: u32 = 1;
/// The table's file name, in the shell's scenes' folder and in a look's.
pub const FILE: &str = "places.toml";
pub const MAX_PLACES: usize = 32;
pub const MAX_ITEMS: usize = 96;
pub const MAX_EXTENSIONS: usize = 24;
/// The most items one place may hold.
pub const MAX_IN_PLACE: usize = 24;
/// The most spacers and separators of each kind.
pub const MAX_SPACERS: usize = 8;

/// The kinds of items VictiDE makes itself: a plugin's indicator
/// (`plugin:ID`), a status-notifier item of the tray (`tray:ID`), a flexible
/// space (`spacer:N`), a line between (`separator:N`).
pub const DYNAMIC_KINDS: [&str; 4] = ["indicator", "tray", "spacer", "separator"];

/// How an item is protected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Protect {
    /// Anyone may hide or move it.
    None,
    /// The person may hide or move it; a plugin may not.
    FromPlugins,
    /// Never hidden, never moved out of its place; the person may move it
    /// along its place. No plugin touches it.
    Always,
}

/// Items VictiDE protects whatever a table says, with what each is for.
pub const PROTECTED: [(&str, Protect, &str); 5] = [
    (
        "capture",
        Protect::Always,
        "says that the screen is being shared or recorded",
    ),
    (
        "screen_sampling",
        Protect::Always,
        "says that a plugin samples the screen's colours",
    ),
    ("lock", Protect::FromPlugins, "locks the session"),
    ("menu_lock", Protect::FromPlugins, "locks the session"),
    (
        "privacy",
        Protect::Always,
        "says that the camera or the microphone is in use",
    ),
];

/// Parts whose places nothing may declare: they are never arranged.
pub const NEVER_ARRANGED: [&str; 6] = ["lock", "greeter", "polkit", "netagent", "portal", "pickers"];

/// The protection of an item id.
pub fn protection(item: &str) -> Protect {
    PROTECTED
        .iter()
        .find(|(n, _, _)| *n == item)
        .map_or(Protect::None, |(_, p, _)| *p)
}

// ── the table ───────────────────────────────────────────────────────────

/// `[[place]]`.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PlaceDef {
    pub id: String,
    /// The shell part that draws it (`bar`, `session`, …).
    pub part: String,
    pub label: String,
    /// Settings shows the places of one group together, so items move
    /// between them by dragging (empty: the part's places together).
    #[serde(default)]
    pub group: String,
    /// The kinds of items it takes.
    pub takes: Vec<String>,
    /// What it shows when nothing else is said, in order. `plugin:*` stands
    /// for the plugins' indicators, `tray:*` for the tray's items.
    #[serde(default)]
    pub default: Vec<String>,
    #[serde(default = "max_default")]
    pub max: usize,
    /// Its scene reads where each item is as a fact (`fact arr.ITEM`):
    /// the items of the kinds it takes are told so (a place whose scene
    /// reads the list, `text arrange.PLACE`, needs none).
    #[serde(default)]
    pub facts: bool,
}

fn max_default() -> usize {
    16
}

/// `[[item]]`.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ItemDef {
    pub id: String,
    /// The shell part that draws it.
    pub part: String,
    pub label: String,
    pub kind: String,
    /// A line more for Settings.
    #[serde(default)]
    pub help: String,
    #[serde(default)]
    pub hideable: Option<bool>,
    #[serde(default)]
    pub movable: Option<bool>,
}

impl ItemDef {
    pub fn protect(&self) -> Protect {
        protection(&self.id)
    }
    pub fn can_hide(&self) -> bool {
        self.protect() != Protect::Always && self.hideable.unwrap_or(true)
    }
    pub fn can_move(&self) -> bool {
        self.protect() != Protect::Always && self.movable.unwrap_or(true)
    }
}

/// `[[extension]]`: a component of the part a derived look may replace
/// (victi-session's docs/looks.md, "Derived looks").
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Extension {
    /// Its name (`clock`, `task_item`).
    pub id: String,
    pub part: String,
    pub label: String,
    /// The file of the look's tree that holds the component, alone.
    pub file: String,
    /// The component's name.
    pub component: String,
    /// Its parameters as the file declares them, each `name: kind`
    /// (`w: number`): what the part hands it.
    pub inputs: Vec<String>,
    /// Bumped whenever the inputs or what the part expects change: a
    /// derived look written for another version is refused.
    pub version: u32,
    /// The room it is given, logical pixels at the default text size: what
    /// it draws past that is cut by the part.
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub help: String,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct TableFile {
    format: u32,
    #[serde(default)]
    place: Vec<PlaceDef>,
    #[serde(default)]
    item: Vec<ItemDef>,
    #[serde(default)]
    extension: Vec<Extension>,
}

/// A table of places, items and extension points.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Table {
    pub places: Vec<PlaceDef>,
    pub items: Vec<ItemDef>,
    pub extensions: Vec<Extension>,
}

/// Whether `id` is a declared item's or a place's id: `[a-z][a-z0-9_]*`, at
/// most 32 bytes (it is a fact's name in a scene).
pub fn valid_name(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 32
        && id.as_bytes()[0].is_ascii_lowercase()
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// What an item id is, by its form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Name<'a> {
    Declared(&'a str),
    Plugin(&'a str),
    Tray(&'a str),
    Spacer(usize),
    Separator(usize),
    /// `plugin:*`, `tray:*` in a default list.
    Every(&'static str),
}

/// Reads an item id; `None` for one of no form.
pub fn name(id: &str) -> Option<Name<'_>> {
    if id == "plugin:*" {
        return Some(Name::Every("indicator"));
    }
    if id == "tray:*" {
        return Some(Name::Every("tray"));
    }
    if let Some(p) = id.strip_prefix("plugin:") {
        return crate::look::manifest::valid_id(p).then_some(Name::Plugin(p));
    }
    if let Some(t) = id.strip_prefix("tray:") {
        return (!t.is_empty() && t.len() <= 64 && t.chars().all(|c| c.is_ascii_graphic() && c != '"' && c != '\\'))
            .then_some(Name::Tray(t));
    }
    for (prefix, kind) in [("spacer:", 0), ("separator:", 1)] {
        if let Some(n) = id.strip_prefix(prefix) {
            let n: usize = n.parse().ok()?;
            if !(1..=MAX_SPACERS).contains(&n) {
                return None;
            }
            return Some(if kind == 0 { Name::Spacer(n) } else { Name::Separator(n) });
        }
    }
    valid_name(id).then_some(Name::Declared(id))
}

/// Who owns a table: VictiDE's own scenes, or a look for the parts it
/// replaces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Owner<'a> {
    Shell,
    Look { parts: &'a [String] },
}

impl Table {
    /// Reads and checks a table's text.
    pub fn parse(text: &str, owner: &Owner) -> Result<Table, String> {
        let f: TableFile = toml::from_str(text).map_err(|e| format!("{FILE}: {}", e.message()))?;
        if f.format != FORMAT {
            return Err(format!(
                "{FILE}: format {} (this VictiDE reads format {FORMAT})",
                f.format
            ));
        }
        let t = Table {
            places: f.place,
            items: f.item,
            extensions: f.extension,
        };
        t.validate(owner)?;
        Ok(t)
    }

    /// Reads `places.toml` of `dir` (none: an empty table).
    pub fn load(dir: &std::path::Path, owner: &Owner) -> Result<Table, String> {
        let p = dir.join(FILE);
        match std::fs::read_to_string(&p) {
            Ok(text) => Table::parse(&text, owner).map_err(|e| format!("{}: {e}", dir.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Table::default()),
            Err(e) => Err(format!("{}: {e}", p.display())),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.places.is_empty() && self.items.is_empty() && self.extensions.is_empty()
    }

    pub fn place(&self, id: &str) -> Option<&PlaceDef> {
        self.places.iter().find(|p| p.id == id)
    }

    pub fn item(&self, id: &str) -> Option<&ItemDef> {
        self.items.iter().find(|i| i.id == id)
    }

    pub fn extension(&self, id: &str) -> Option<&Extension> {
        self.extensions.iter().find(|e| e.id == id)
    }

    /// The places of a part, in the table's order.
    pub fn places_of<'a>(&'a self, part: &'a str) -> impl Iterator<Item = &'a PlaceDef> + 'a {
        self.places.iter().filter(move |p| p.part == part)
    }

    /// The items of a part that are told as facts (`fact arr.ITEM`): those
    /// of the kinds a place of the part with `facts` takes.
    pub fn fact_items<'a>(&'a self, part: &'a str) -> impl Iterator<Item = &'a ItemDef> + 'a {
        let kinds: BTreeSet<&str> = self
            .places_of(part)
            .filter(|p| p.facts)
            .flat_map(|p| p.takes.iter().map(String::as_str))
            .collect();
        self.items
            .iter()
            .filter(move |i| i.part == part && kinds.contains(i.kind.as_str()))
    }

    /// The parts that have places.
    pub fn parts(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for p in &self.places {
            if !out.contains(&p.part) {
                out.push(p.part.clone());
            }
        }
        out
    }

    fn validate(&self, owner: &Owner) -> Result<(), String> {
        if self.places.len() > MAX_PLACES {
            return Err(format!("{FILE}: at most {MAX_PLACES} places"));
        }
        if self.items.len() > MAX_ITEMS {
            return Err(format!("{FILE}: at most {MAX_ITEMS} items"));
        }
        if self.extensions.len() > MAX_EXTENSIONS {
            return Err(format!("{FILE}: at most {MAX_EXTENSIONS} extension points"));
        }
        let one_line =
            |s: &str, max: usize| !s.trim().is_empty() && s.chars().count() <= max && !s.chars().any(char::is_control);
        let part_ok = |part: &str, what: &str| -> Result<(), String> {
            if NEVER_ARRANGED.contains(&part) {
                return Err(format!(
                    "{what}: the part \"{part}\" is never arranged or extended (it holds the session's or the system's security)"
                ));
            }
            match owner {
                Owner::Shell => Ok(()),
                Owner::Look { parts } => {
                    if parts.iter().any(|p| p == part) {
                        Ok(())
                    } else {
                        Err(format!(
                            "{what}: the look does not replace the part \"{part}\" ([parts.{part}]): its places are VictiDE's"
                        ))
                    }
                }
            }
        };
        let mut seen = BTreeSet::new();
        for i in &self.items {
            let what = format!("item \"{}\"", i.id);
            if !valid_name(&i.id) {
                return Err(format!(
                    "{FILE}: {what}: an id of lower-case letters, digits and '_', starting with a letter, at most 32 bytes"
                ));
            }
            if !seen.insert(i.id.clone()) {
                return Err(format!("{FILE}: {what} is declared twice"));
            }
            part_ok(&i.part, &format!("{FILE}: {what}"))?;
            if !valid_name(&i.kind) || DYNAMIC_KINDS.contains(&i.kind.as_str()) && i.kind != "indicator" {
                return Err(format!(
                    "{FILE}: {what}: kind \"{}\" (a name of its own, or indicator; tray, spacer and separator are VictiDE's)",
                    i.kind
                ));
            }
            if !one_line(&i.label, 60) || i.help.chars().count() > 200 || i.help.chars().any(char::is_control) {
                return Err(format!(
                    "{FILE}: {what}: a label of 1 to 60 characters and a help of one line"
                ));
            }
            if let Some((_, p, why)) = PROTECTED.iter().find(|(n, _, _)| *n == i.id) {
                let weaker = match p {
                    Protect::Always => i.hideable == Some(true) || i.movable == Some(true),
                    _ => false,
                };
                if weaker {
                    return Err(format!(
                        "{FILE}: {what} {why}: no look may declare it hideable or movable"
                    ));
                }
            }
        }
        let mut places = BTreeSet::new();
        for p in &self.places {
            let what = format!("place \"{}\"", p.id);
            if !valid_name(&p.id) {
                return Err(format!(
                    "{FILE}: {what}: an id of lower-case letters, digits and '_', starting with a letter"
                ));
            }
            if seen.contains(&p.id) || !places.insert(p.id.clone()) {
                return Err(format!("{FILE}: {what} is declared twice"));
            }
            part_ok(&p.part, &format!("{FILE}: {what}"))?;
            if !valid_name(&p.part) {
                return Err(format!("{FILE}: {what}: part \"{}\" is not a part's name", p.part));
            }
            if !one_line(&p.label, 60) || p.group.chars().count() > 60 || p.group.chars().any(char::is_control) {
                return Err(format!("{FILE}: {what}: a label of 1 to 60 characters"));
            }
            if p.takes.is_empty() || p.takes.len() > 8 || !p.takes.iter().all(|k| valid_name(k)) {
                return Err(format!("{FILE}: {what}: takes 1 to 8 kinds of items"));
            }
            if p.max == 0 || p.max > MAX_IN_PLACE {
                return Err(format!("{FILE}: {what}: max from 1 to {MAX_IN_PLACE}"));
            }
            if p.default.len() > p.max + 1 {
                return Err(format!("{FILE}: {what}: more defaults than it holds"));
            }
            let mut d = BTreeSet::new();
            for e in &p.default {
                let kind = match name(e) {
                    Some(Name::Declared(n)) => match self.item(n) {
                        Some(i) if i.part == p.part => i.kind.clone(),
                        Some(_) => return Err(format!("{FILE}: {what}: \"{e}\" is an item of another part")),
                        None => return Err(format!("{FILE}: {what}: \"{e}\" is not an item of the table")),
                    },
                    Some(Name::Every(k)) => k.to_owned(),
                    Some(Name::Spacer(_)) => "spacer".into(),
                    Some(Name::Separator(_)) => "separator".into(),
                    _ => {
                        return Err(format!(
                            "{FILE}: {what}: \"{e}\" in a default (an item of the table, plugin:*, tray:*, spacer:N or separator:N)"
                        ));
                    }
                };
                if !p.takes.contains(&kind) {
                    return Err(format!("{FILE}: {what} does not take \"{e}\" (a {kind})"));
                }
                if !d.insert(e.clone()) {
                    return Err(format!("{FILE}: {what}: \"{e}\" twice"));
                }
            }
        }
        for i in &self.items {
            if i.protect() == Protect::Always && !self.places.iter().any(|p| p.default.contains(&i.id)) {
                return Err(format!(
                    "{FILE}: item \"{}\" must be in a place's defaults: it is never hidden",
                    i.id
                ));
            }
        }
        // An item is in at most one place's defaults.
        let mut placed = BTreeSet::new();
        for p in &self.places {
            for e in &p.default {
                if matches!(name(e), Some(Name::Declared(_))) && !placed.insert(e.clone()) {
                    return Err(format!("{FILE}: \"{e}\" is in the defaults of two places"));
                }
            }
        }
        let mut ext = BTreeSet::new();
        for x in &self.extensions {
            let what = format!("extension \"{}\"", x.id);
            if !valid_name(&x.id) || !ext.insert(x.id.clone()) {
                return Err(format!(
                    "{FILE}: {what}: a new id of lower-case letters, digits and '_'"
                ));
            }
            part_ok(&x.part, &format!("{FILE}: {what}"))?;
            if !crate::look::manifest::valid_inner_path(&x.file) || !x.file.ends_with(".scn") {
                return Err(format!(
                    "{FILE}: {what}: file \"{}\" is not a scene inside the tree",
                    x.file
                ));
            }
            if !x.component.chars().next().is_some_and(|c| c.is_ascii_uppercase())
                || !x.component.chars().all(|c| c.is_ascii_alphanumeric())
                || x.component.len() > 48
            {
                return Err(format!(
                    "{FILE}: {what}: component \"{}\" is not a component's name",
                    x.component
                ));
            }
            if x.inputs.len() > 16 || !x.inputs.iter().all(|i| valid_input(i)) {
                return Err(format!(
                    "{FILE}: {what}: inputs are at most 16 parameters written `name: kind`"
                ));
            }
            if x.version == 0 || x.width == 0 || x.height == 0 || x.width > 4096 || x.height > 4096 {
                return Err(format!("{FILE}: {what}: a version from 1 and a room of 1 to 4096 px"));
            }
            if !one_line(&x.label, 60) {
                return Err(format!("{FILE}: {what}: a label of 1 to 60 characters"));
            }
        }
        Ok(())
    }

    /// The table in effect: VictiDE's own, without the places, items and
    /// extension points of the parts a look replaces, and the look's own.
    pub fn effective(shell: &Table, look: Option<&Table>, replaced: &[String]) -> Table {
        let mut t = Table {
            places: shell
                .places
                .iter()
                .filter(|p| !replaced.contains(&p.part))
                .cloned()
                .collect(),
            items: Vec::new(),
            extensions: shell
                .extensions
                .iter()
                .filter(|x| !replaced.contains(&x.part))
                .cloned()
                .collect(),
        };
        t.items = shell
            .items
            .iter()
            .filter(|i| !replaced.contains(&i.part))
            .cloned()
            .collect();
        if let Some(l) = look {
            for i in &l.items {
                t.items.retain(|x| x.id != i.id);
                t.items.push(i.clone());
            }
            t.places.retain(|p| !l.places.iter().any(|q| q.id == p.id));
            t.places.extend(l.places.iter().cloned());
            t.extensions.extend(l.extensions.iter().cloned());
        }
        t
    }

    /// VictiDE's own bar, with the modules shell.toml's `[bar] modules_*`
    /// names as its places' defaults (those lists were how the bar was
    /// arranged before places; a file that sets them keeps its bar).
    pub fn with_bar_modules(mut self, bar: &crate::BarConfig) -> Table {
        let d = crate::BarConfig::default();
        if (&bar.modules_left, &bar.modules_center, &bar.modules_right)
            == (&d.modules_left, &d.modules_center, &d.modules_right)
        {
            return self;
        }
        let names = |l: &[crate::BarModule]| -> Vec<String> { l.iter().map(|m| m.name().to_owned()).collect() };
        let legacy: BTreeSet<String> = crate::BarModule::ALL.iter().map(|m| m.name().to_owned()).collect();
        for (place, list) in [
            ("bar_start", names(&bar.modules_left)),
            ("bar_centre", names(&bar.modules_center)),
            ("bar_end", names(&bar.modules_right)),
        ] {
            let Some(p) = self.places.iter_mut().find(|p| p.id == place && p.part == "bar") else {
                continue;
            };
            // The items that are not the file's modules (the bell, the
            // power button…) keep their places; the file's go where it says.
            let keep_head: Vec<String> = p
                .default
                .iter()
                .take_while(|e| !legacy.contains(*e))
                .filter(|e| !legacy.contains(*e))
                .cloned()
                .collect();
            let keep_tail: Vec<String> = p
                .default
                .iter()
                .skip(keep_head.len())
                .filter(|e| !legacy.contains(*e))
                .cloned()
                .collect();
            p.default = keep_head.into_iter().chain(list).chain(keep_tail).collect();
        }
        // What followed a module on the bar before places follows it still:
        // the music before the clock, the updates before the network and
        // Bluetooth after it.
        for (follower, anchor, after) in [
            ("media", "clock", false),
            ("updates", "network", false),
            ("bluetooth", "network", true),
        ] {
            let bar = |p: &PlaceDef| p.part == "bar";
            if !self
                .places
                .iter()
                .filter(|p| bar(p))
                .any(|p| p.default.iter().any(|d| d == follower))
            {
                continue;
            }
            let Some(pi) = self
                .places
                .iter()
                .position(|p| bar(p) && p.default.iter().any(|d| d == anchor))
            else {
                continue;
            };
            for p in self.places.iter_mut().filter(|p| bar(p)) {
                p.default.retain(|d| d != follower);
            }
            let d = &mut self.places[pi].default;
            let at = d.iter().position(|x| x == anchor).expect("the anchor is there") + usize::from(after);
            d.insert(at, follower.to_owned());
        }
        self
    }
}

/// A parameter written `name: kind` (`w: number`, `top: bool = false`).
fn valid_input(s: &str) -> bool {
    let Some((n, k)) = s.split_once(':') else { return false };
    let n = n.trim();
    let k = k.trim();
    let kind = k.split('=').next().unwrap_or("").trim();
    !n.is_empty()
        && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && matches!(
            kind,
            "number" | "bool" | "text" | "color" | "image" | "record" | "event"
        )
        && s.len() <= 64
}

// ── the person's arrangement and the plugins' ───────────────────────────

/// An arrangement: for some places the items in them in order, and the
/// items hidden. What it does not name is left to the layers under it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Arrangement {
    pub places: BTreeMap<String, Vec<String>>,
    pub hidden: Vec<String>,
}

impl Arrangement {
    /// Reads `[look.arrangement.ID]` (a table of lists of words): what is
    /// not a list of words is said and left out.
    pub fn from_table(t: &toml::Table) -> (Arrangement, Vec<String>) {
        let mut a = Arrangement::default();
        let mut notes = Vec::new();
        for (k, v) in t {
            let Some(list) = v.as_array() else {
                notes.push(format!("{k}: not a list of items: left out"));
                continue;
            };
            let words: Vec<String> = list.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect();
            if words.len() != list.len() {
                notes.push(format!("{k}: only words are items: the rest left out"));
            }
            if k == "hidden" {
                a.hidden = words;
            } else {
                a.places.insert(k.clone(), words);
            }
        }
        (a, notes)
    }

    pub fn to_table(&self) -> toml::Table {
        let mut t = toml::Table::new();
        let list = |l: &[String]| toml::Value::Array(l.iter().map(|s| toml::Value::String(s.clone())).collect());
        for (k, v) in &self.places {
            t.insert(k.clone(), list(v));
        }
        if !self.hidden.is_empty() {
            t.insert("hidden".into(), list(&self.hidden));
        }
        t
    }

    pub fn is_empty(&self) -> bool {
        self.places.is_empty() && self.hidden.is_empty()
    }

    /// Whether it says anything about `item`.
    pub fn names(&self, item: &str) -> bool {
        self.hidden.iter().any(|h| h == item) || self.places.values().any(|l| l.iter().any(|x| x == item))
    }
}

/// One change a plugin asks for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Op {
    /// The item shown in the place (added, or moved there), before another
    /// item of it, or at a position (from 0), or at its end.
    Place {
        item: String,
        place: String,
        #[serde(default)]
        before: Option<String>,
        #[serde(default)]
        at: Option<usize>,
    },
    /// The item not shown.
    Hide { item: String },
}

impl Op {
    pub fn item(&self) -> &str {
        match self {
            Op::Place { item, .. } | Op::Hide { item } => item,
        }
    }
}

/// The most changes one plugin keeps.
pub const MAX_OPS: usize = 32;

/// What a plugin asks, checked before it is kept: the forms, and never an
/// item VictiDE protects. The names need not be the look in use's (another
/// look may have them): those are said when the layers are worked out.
pub fn check_ops(ops: &[Op]) -> Result<(), String> {
    if ops.len() > MAX_OPS {
        return Err(format!("at most {MAX_OPS} changes"));
    }
    for op in ops {
        let item = op.item();
        let Some(n) = name(item) else {
            return Err(format!("\"{item}\" is not an item's name"));
        };
        if matches!(n, Name::Every(_)) {
            return Err(format!("\"{item}\" is not one item"));
        }
        if let Some((_, _, why)) = PROTECTED.iter().find(|(p, _, _)| *p == item) {
            return Err(format!("\"{item}\" {why}: no plugin may hide or move it"));
        }
        if let Op::Place { place, before, .. } = op {
            if !valid_name(place) {
                return Err(format!("\"{place}\" is not a place's name"));
            }
            if let Some(b) = before
                && name(b).is_none()
            {
                return Err(format!("\"{b}\" is not an item's name"));
            }
        }
    }
    Ok(())
}

/// A plugin's changes, while it runs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub plugin: String,
    /// Its name, as Settings says who moved something.
    pub name: String,
    pub ops: Vec<Op>,
}

/// What VictiDE knows now that the table cannot: the plugins that show an
/// indicator (id, name) and the tray's items (id, title).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Live {
    pub plugins: Vec<(String, String)>,
    pub tray: Vec<(String, String)>,
}

// ── working it out ──────────────────────────────────────────────────────

/// Who put an item where it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "by", content = "plugin", rename_all = "kebab-case")]
pub enum By {
    /// The look (its table, or its default arrangement).
    Look,
    /// The person.
    Person,
    /// A plugin (its id).
    Plugin(String),
}

/// An item where the layers put it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Placed {
    pub item: String,
    pub label: String,
    pub kind: String,
    pub by: By,
}

/// The arrangement in effect.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Resolved {
    /// Each place of the table, in its order, with what it shows.
    pub places: Vec<(String, Vec<Placed>)>,
    /// What is not shown: hidden (by the person or a plugin), or offered by
    /// the look and not shown by default (`by` the look).
    pub hidden: Vec<Placed>,
    /// What was left out and why: a name the look does not have, a
    /// plugin's change the person's choice wins over, a protected item.
    pub notes: Vec<String>,
}

impl Resolved {
    pub fn shown(&self, place: &str) -> Vec<&str> {
        self.places
            .iter()
            .find(|(p, _)| p == place)
            .map(|(_, l)| l.iter().map(|x| x.item.as_str()).collect())
            .unwrap_or_default()
    }

    /// Where an item is: its place and its position there.
    pub fn find(&self, item: &str) -> Option<(&str, usize)> {
        self.places
            .iter()
            .find_map(|(p, l)| l.iter().position(|x| x.item == item).map(|i| (p.as_str(), i)))
    }

    pub fn hidden_entry(&self, item: &str) -> Option<&Placed> {
        self.hidden.iter().find(|x| x.item == item)
    }
}

/// What an item is, for the table in effect and what is live: its kind,
/// its label, whether it may be hidden and moved, its protection.
#[derive(Debug, Clone, PartialEq)]
pub struct Known {
    pub kind: String,
    pub label: String,
    pub hide: bool,
    pub moves: bool,
    pub protect: Protect,
}

pub fn known(t: &Table, live: &Live, item: &str) -> Option<Known> {
    let plain = |kind: &str, label: String| Known {
        kind: kind.to_owned(),
        label,
        hide: true,
        moves: true,
        protect: Protect::None,
    };
    match name(item)? {
        Name::Declared(n) => t.item(n).map(|i| Known {
            kind: i.kind.clone(),
            label: i.label.clone(),
            hide: i.can_hide(),
            moves: i.can_move(),
            protect: i.protect(),
        }),
        Name::Plugin(p) => live
            .plugins
            .iter()
            .find(|(id, _)| id == p)
            .map(|(_, n)| plain("indicator", n.clone())),
        Name::Tray(id) => Some(plain(
            "tray",
            live.tray
                .iter()
                .find(|(i, _)| i == id)
                .map_or_else(|| id.to_owned(), |(_, t)| t.clone()),
        )),
        Name::Spacer(n) => Some(plain(
            "spacer",
            if n == 1 { "Space".into() } else { format!("Space {n}") },
        )),
        Name::Separator(n) => Some(plain(
            "separator",
            if n == 1 {
                "Separator".into()
            } else {
                format!("Separator {n}")
            },
        )),
        Name::Every(k) => Some(plain(
            k,
            if k == "tray" {
                "The tray's items".into()
            } else {
                "The plugins' indicators".into()
            },
        )),
    }
}

/// Whether a name may be said in a layer without a note though it is not
/// live now: a plugin that is not running (a tray item is always known: the
/// part that draws the tray shows it while it is there).
fn quietly_absent(item: &str) -> bool {
    matches!(name(item), Some(Name::Plugin(_)))
}

struct Work<'a> {
    t: &'a Table,
    live: &'a Live,
    places: Vec<Vec<Placed>>,
    hidden: Vec<Placed>,
    notes: Vec<String>,
}

impl Work<'_> {
    fn idx(&self, place: &str) -> Option<usize> {
        self.t.places.iter().position(|p| p.id == place)
    }

    fn where_is(&self, item: &str) -> Option<(usize, usize)> {
        self.places
            .iter()
            .enumerate()
            .find_map(|(p, l)| l.iter().position(|x| x.item == item).map(|i| (p, i)))
    }

    fn take(&mut self, item: &str) -> Option<(Option<(usize, usize)>, Placed)> {
        if let Some((p, i)) = self.where_is(item) {
            return Some((Some((p, i)), self.places[p].remove(i)));
        }
        let h = self.hidden.iter().position(|x| x.item == item)?;
        Some((None, self.hidden.remove(h)))
    }

    fn entry(&self, item: &str, by: By) -> Option<Placed> {
        let k = known(self.t, self.live, item)?;
        Some(Placed {
            item: item.to_owned(),
            label: k.label,
            kind: k.kind,
            by,
        })
    }

    /// The place an item was put in by the table (a protected item stays
    /// there).
    fn home(&self, item: &str) -> Option<usize> {
        self.t.places.iter().position(|p| p.default.iter().any(|d| d == item))
    }
}

/// Works out what each place shows.
///
/// `look` is the look's own default arrangement (a derived look's), under
/// the plugins'; `person` is victi.toml's, over everything.
pub fn resolve(t: &Table, look: Option<&Arrangement>, layers: &[Layer], person: &Arrangement, live: &Live) -> Resolved {
    let mut w = Work {
        t,
        live,
        places: vec![Vec::new(); t.places.len()],
        hidden: Vec::new(),
        notes: Vec::new(),
    };
    // 1. The table's defaults.
    let mut placed: BTreeSet<String> = BTreeSet::new();
    for (pi, p) in t.places.iter().enumerate() {
        for d in &p.default {
            match name(d) {
                Some(Name::Every("indicator")) => {
                    for (id, _) in &live.plugins {
                        let item = format!("plugin:{id}");
                        if placed.insert(item.clone())
                            && let Some(e) = w.entry(&item, By::Look)
                        {
                            w.places[pi].push(e);
                        }
                    }
                }
                Some(Name::Every(_)) => {
                    if let Some(e) = w.entry(d, By::Look) {
                        w.places[pi].push(e);
                    }
                }
                Some(Name::Spacer(_)) | Some(Name::Separator(_)) | Some(Name::Declared(_)) => {
                    if placed.insert(d.clone())
                        && let Some(e) = w.entry(d, By::Look)
                    {
                        w.places[pi].push(e);
                    }
                }
                _ => {}
            }
        }
    }
    for i in &t.items {
        if !placed.contains(&i.id)
            && let Some(e) = w.entry(&i.id, By::Look)
        {
            w.hidden.push(e);
        }
    }
    for (id, _) in &live.plugins {
        let item = format!("plugin:{id}");
        if !placed.contains(&item)
            && let Some(e) = w.entry(&item, By::Look)
        {
            w.hidden.push(e);
        }
    }
    // 2. The look's own arrangement.
    if let Some(a) = look {
        apply(&mut w, a, &By::Look, "the look");
    }
    // 3. The plugins', in the order they were enabled.
    for l in layers {
        for op in &l.ops {
            let item = op.item();
            let who = &l.name;
            if protection(item) != Protect::None {
                w.notes
                    .push(format!("{who} may not move or hide \"{item}\": left where it is"));
                continue;
            }
            if person.names(item) {
                w.notes.push(format!(
                    "{who}'s change of \"{item}\" is not applied: you arranged it yourself"
                ));
                continue;
            }
            let Some(k) = known(t, live, item) else {
                if !quietly_absent(item) {
                    w.notes.push(format!("{who}: this look has no \"{item}\""));
                }
                continue;
            };
            match op {
                Op::Hide { .. } => {
                    if !k.hide {
                        w.notes.push(format!("{who}: \"{}\" cannot be hidden", k.label));
                        continue;
                    }
                    if let Some((_, mut e)) = w.take(item) {
                        e.by = By::Plugin(l.plugin.clone());
                        w.hidden.push(e);
                    }
                }
                Op::Place { place, before, at, .. } => {
                    let Some(pi) = w.idx(place) else {
                        w.notes.push(format!("{who}: this look has no place \"{place}\""));
                        continue;
                    };
                    if !t.places[pi].takes.contains(&k.kind) {
                        w.notes
                            .push(format!("{who}: \"{}\" does not go in {}", k.label, t.places[pi].label));
                        continue;
                    }
                    let now = w.where_is(item).map(|(p, _)| p);
                    if !k.moves && now.is_some_and(|p| p != pi) {
                        w.notes.push(format!("{who}: \"{}\" stays in its place", k.label));
                        continue;
                    }
                    let Some((_, mut e)) = w.take(item).or_else(|| w.entry(item, By::Look).map(|e| (None, e))) else {
                        continue;
                    };
                    e.by = By::Plugin(l.plugin.clone());
                    let list = &mut w.places[pi];
                    let pos = before
                        .as_ref()
                        .and_then(|b| list.iter().position(|x| x.item == *b))
                        .or(*at)
                        .unwrap_or(list.len())
                        .min(list.len());
                    list.insert(pos, e);
                }
            }
        }
    }
    // 4. The person's.
    apply(&mut w, person, &By::Person, "your arrangement");
    // Each place holds what it may.
    for (pi, p) in t.places.iter().enumerate() {
        while w.places[pi].len() > p.max {
            let e = w.places[pi].pop().expect("longer than max");
            w.notes
                .push(format!("{}: at most {}; \"{}\" not shown", p.label, p.max, e.label));
            w.hidden.push(e);
        }
    }
    Resolved {
        places: t
            .places
            .iter()
            .map(|p| p.id.clone())
            .zip(std::mem::take(&mut w.places))
            .collect(),
        hidden: w.hidden,
        notes: w.notes,
    }
}

/// An arrangement laid over what the layers under it did.
fn apply(w: &mut Work, a: &Arrangement, by: &By, whose: &str) {
    for (place, list) in &a.places {
        let Some(pi) = w.idx(place) else {
            w.notes
                .push(format!("{whose}: this look has no place \"{place}\": left out"));
            continue;
        };
        let takes = w.t.places[pi].takes.clone();
        // Where the layers under it had each item of this place.
        let before: Vec<String> = w.places[pi].iter().map(|x| x.item.clone()).collect();
        let mut mine: Vec<Placed> = Vec::new();
        let mut seen = BTreeSet::new();
        for item in list {
            if !seen.insert(item.clone()) {
                continue;
            }
            let Some(k) = known(w.t, w.live, item) else {
                if !quietly_absent(item) {
                    w.notes.push(format!("{whose}: this look has no \"{item}\": left out"));
                }
                continue;
            };
            if !takes.contains(&k.kind) {
                w.notes.push(format!(
                    "{whose}: \"{}\" does not go in {}: left where it was",
                    k.label, w.t.places[pi].label
                ));
                continue;
            }
            let now = w.where_is(item).map(|(p, _)| p);
            let home = w.home(item);
            if !k.moves && now.or(home).is_some_and(|p| p != pi) {
                w.notes.push(format!("{whose}: \"{}\" stays in its place", k.label));
                continue;
            }
            if !k.hide && now.is_none() && home.is_some_and(|h| h != pi) {
                continue;
            }
            // `tray:*` and `plugin:*` may be in several places: each its own.
            let every = matches!(name(item), Some(Name::Every(_)));
            let taken = if every {
                w.places[pi]
                    .iter()
                    .position(|x| x.item == *item)
                    .map(|i| w.places[pi].remove(i))
            } else {
                w.take(item).map(|(_, e)| e)
            };
            let e = match taken {
                Some(mut e) => {
                    e.by = by.clone();
                    e
                }
                None => match w.entry(item, by.clone()) {
                    Some(e) => e,
                    None => continue,
                },
            };
            mine.push(e);
        }
        // What the layers under it left in this place keeps its position as
        // near as it can.
        let rest = std::mem::take(&mut w.places[pi]);
        let mut out = mine;
        for r in rest {
            let at = before
                .iter()
                .position(|b| *b == r.item)
                .unwrap_or(out.len())
                .min(out.len());
            out.insert(at, r);
        }
        w.places[pi] = out;
    }
    for item in &a.hidden {
        let Some(k) = known(w.t, w.live, item) else {
            if !quietly_absent(item) {
                w.notes.push(format!("{whose}: this look has no \"{item}\": left out"));
            }
            continue;
        };
        if !k.hide {
            w.notes.push(format!("{whose}: \"{}\" is always shown", k.label));
            continue;
        }
        if let Some((_, mut e)) = w.take(item) {
            e.by = by.clone();
            w.hidden.push(e);
        }
    }
}

// ── what the scenes are told ────────────────────────────────────────────

/// One place's items as a scene is told them: `text arrange.PLACE` (a JSON
/// list of ids, shown items only, in order).
pub fn place_line(place: &str, items: &[Placed]) -> String {
    let ids: Vec<&str> = items.iter().map(|x| x.item.as_str()).collect();
    format!("text arrange.{place} {}", json_words(&ids))
}

/// A JSON list of words (ids never hold a quote, a backslash or a control
/// character: [`name`] refuses them).
pub fn json_words(words: &[&str]) -> String {
    let mut out = String::from("[");
    for (i, w) in words.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push('"');
        for c in w.chars() {
            match c {
                '"' | '\\' => {
                    out.push('\\');
                    out.push(c);
                }
                c if c.is_control() => {}
                c => out.push(c),
            }
        }
        out.push('"');
    }
    out.push(']');
    out
}

/// Where each item of a part told as a fact ([`Table::fact_items`]) is:
/// `fact arr.ITEM N` with N = 100 ×
/// its place's index among the part's places (the table's order) + its
/// position there, -1 when it is not shown.
pub fn item_lines(t: &Table, r: &Resolved, part: &str) -> Vec<String> {
    let places: Vec<&str> = t.places_of(part).map(|p| p.id.as_str()).collect();
    t.fact_items(part)
        .map(|i| i.id.as_str())
        .map(|item| {
            let n = r
                .find(item)
                .and_then(|(p, i)| places.iter().position(|x| *x == p).map(|pi| (pi * 100 + i) as i64))
                .unwrap_or(-1);
            format!("fact arr.{item} {n}")
        })
        .collect()
}

/// Every line a part's scenes may be told: `text arrange.PLACE` for each of
/// its places, `fact arr.ITEM` for its items and `text arrange.hidden`.
pub fn scene_lines(t: &Table, r: &Resolved, part: &str) -> Vec<String> {
    if t.places_of(part).next().is_none() {
        return Vec::new();
    }
    let mut out: Vec<String> = r
        .places
        .iter()
        .filter(|(p, _)| t.place(p).is_some_and(|d| d.part == part))
        .map(|(p, l)| place_line(p, l))
        .collect();
    out.extend(item_lines(t, r, part));
    out.push(hidden_line(r));
    out
}

/// `text arrange.hidden`: the items VictiDE makes that are not shown (a
/// tray item, the tray's rest, a plugin's indicator), which a place's
/// `tray:*` or `plugin:*` must leave out.
pub fn hidden_line(r: &Resolved) -> String {
    let ids: Vec<&str> = r
        .hidden
        .iter()
        .map(|x| x.item.as_str())
        .filter(|i| matches!(name(i), Some(Name::Tray(_) | Name::Plugin(_) | Name::Every(_))))
        .collect();
    format!("text arrange.hidden {}", json_words(&ids))
}

// ── the person's changes ────────────────────────────────────────────────

/// The person puts `item` in `place` at `at` (from 0; past the end: last).
/// Returns the person's arrangement as it then is.
pub fn person_place(
    t: &Table,
    live: &Live,
    now: &Resolved,
    person: &Arrangement,
    item: &str,
    place: &str,
    at: usize,
) -> Result<Arrangement, String> {
    let k = known(t, live, item).ok_or_else(|| format!("this look has no \"{item}\""))?;
    let p = t
        .place(place)
        .ok_or_else(|| format!("this look has no place \"{place}\""))?;
    if !p.takes.contains(&k.kind) {
        return Err(format!("{} does not go in {}", k.label, p.label));
    }
    let from = now.find(item).map(|(p, _)| p.to_owned());
    if !k.moves && from.as_deref().is_some_and(|f| f != place) {
        return Err(format!("{} stays in its place", k.label));
    }
    if !k.hide && from.is_none() {
        return Err(format!("{} is always shown", k.label));
    }
    let mut a = person.clone();
    a.hidden.retain(|h| h != item);
    // Its place as it is now, with it where the person put it: all of it
    // the person's from now on.
    let mut list = not_plugins(now, place);
    list.retain(|x| x != item);
    let at = at.min(list.len());
    list.insert(at, item.to_owned());
    if list.len() > p.max {
        return Err(format!("{} holds at most {}", p.label, p.max));
    }
    for (k2, l) in a.places.iter_mut() {
        if k2 != place {
            l.retain(|x| x != item);
        }
    }
    // The place it left keeps its order as the person sees it.
    if let Some(f) = from.as_deref()
        && f != place
    {
        let left: Vec<String> = not_plugins(now, f).into_iter().filter(|x| x != item).collect();
        a.places.insert(f.to_owned(), left);
    }
    a.places.insert(place.to_owned(), list);
    Ok(a)
}

/// A place's items as shown, without those a plugin put there (they stay
/// the plugin's, and go with it).
fn not_plugins(now: &Resolved, place: &str) -> Vec<String> {
    now.places
        .iter()
        .find(|(p, _)| p == place)
        .map(|(_, l)| {
            l.iter()
                .filter(|x| !matches!(x.by, By::Plugin(_)))
                .map(|x| x.item.clone())
                .collect()
        })
        .unwrap_or_default()
}

/// The person hides `item`.
pub fn person_hide(t: &Table, live: &Live, person: &Arrangement, item: &str) -> Result<Arrangement, String> {
    let k = known(t, live, item).ok_or_else(|| format!("this look has no \"{item}\""))?;
    if !k.hide {
        let why = PROTECTED
            .iter()
            .find(|(n, _, _)| *n == item)
            .map_or("it is always shown".to_owned(), |(_, _, w)| format!("it {w}"));
        return Err(format!("{} cannot be hidden: {why}", k.label));
    }
    let mut a = person.clone();
    for l in a.places.values_mut() {
        l.retain(|x| x != item);
    }
    if !a.hidden.iter().any(|h| h == item) {
        a.hidden.push(item.to_owned());
    }
    Ok(a)
}

/// The person's choices for a place taken back: its order, and the items
/// they hid that the look shows there.
pub fn person_reset_place(t: &Table, person: &Arrangement, place: &str) -> Arrangement {
    let mut a = person.clone();
    a.places.remove(place);
    if let Some(p) = t.place(place) {
        a.hidden.retain(|h| !p.default.contains(h));
    }
    a
}

#[cfg(test)]
mod tests;
