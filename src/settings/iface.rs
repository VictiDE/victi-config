//! The settings as any program may show and change them: the pages, their
//! rows (what each is, its range or its choices, its value and its default),
//! a value set or reset. VictiDE's Settings window reads and writes through
//! these functions, and the shell's supervisor answers them on its socket
//! (`victi-shell msg settings …`), so a look can draw VictiDE's settings in
//! its own style and change them exactly as the window does: checked against
//! the catalogue's range or choices, validated by victi-config, written with
//! the file's comments kept, only the key that changed.
//!
//! A row's `id` is the catalogue's ([`super::catalog::SETTINGS`]) for a
//! plain setting; the parts of a page with structure have ids of their own:
//! `session_action:NAME` (a switch of the session menu), `bind:N` (the N-th
//! shortcut of the effective list), `unbound:K` (the K-th default shortcut the
//! list leaves out). What only VictiDE's Settings can draw (keyboard layouts,
//! window rules, the arrangement of the displays…) is an `open` row naming
//! the page to open there.

use std::collections::BTreeMap;

use serde::Serialize;
use toml::Value;

use super::catalog::{self, Ctl, MODES, Page, SESSION_ACTIONS, SETTINGS, Setting, UNREAD};
use super::edit::{KeyPath, Op};
use super::store::{Doc, Kind, Parsed, Refused, Store, defaults, lookup};

/// A page, as the sidebar shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PageInfo {
    pub id: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
    /// A glyph's name for it (`palette`, `display`, `keyboard`…).
    pub icon: &'static str,
    /// How many rows the interface gives for it.
    pub rows: usize,
    /// What only VictiDE's Settings draws on it, in words (each an `open` row).
    pub elsewhere: Vec<&'static str>,
}

/// One of a choice's values.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

/// One row of a page.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Row {
    pub id: String,
    pub page: &'static str,
    /// The card it is in (the window's section).
    pub section: String,
    /// `toggle`, `number`, `slider`, `choice`, `text`, `words` (a command
    /// typed as one line), `colour` (`#rrggbb`), `binding` (a shortcut: its
    /// value is the chord), `note` (words only), `open` (a page of VictiDE's
    /// Settings: `value` is the page's id), `list` (values in `items`,
    /// added from `add` or typed, taken out and, when `ordered`, moved:
    /// `msg settings add|remove|move ID …`) or `records` (entries of a list
    /// of tables in `items`, each with a page of its own: `rows ID:N`; a new
    /// one from `rows ID:new`, written with `add ID {…}`).
    pub kind: &'static str,
    pub label: String,
    /// The line under the label.
    pub help: String,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
    pub unit: String,
    pub decimals: usize,
    pub choices: Vec<Choice>,
    /// The value in effect (the default when the file leaves it out; none
    /// for an optional setting that is not set).
    pub value: Option<Value>,
    /// The value for a person (`On`, `12 px`, a choice's label, keycaps;
    /// for a text left empty, what empty means: `Automatic`, `None`…).
    pub shown: String,
    /// What a field of a `text` or `words` row shows while it is empty: an
    /// example of what it takes.
    pub placeholder: String,
    pub default: Option<Value>,
    /// The file sets it to something else than the default.
    pub modified: bool,
    pub enabled: bool,
    /// Why not, when it is not.
    pub why: String,
    /// `metator.toml`… (empty for a row of no file).
    pub file: &'static str,
    pub key: String,
    /// More words a search finds it by.
    pub words: &'static str,
    /// The page of the shell look applied that has a control of its own
    /// for this setting (the look's `[shell.owns]`), or empty: a look that
    /// shows VictiDE's settings draws a way to that page in this row's
    /// place.
    pub owner: String,
    /// A `list`'s values or a `records`' entries, in order.
    pub items: Vec<Item>,
    /// Whether the order of `items` means something (they can be moved).
    pub ordered: bool,
    /// What a `list` adds from (empty: a value is typed, `placeholder` an
    /// example); for a `choice` row that has many, the same as `choices`.
    pub add: Vec<Choice>,
    /// The page of an entry this row is (`bindings:4`, `rules:2`), or that
    /// a `records` row's entries have (`rules`): `rows` of it lists its
    /// fields.
    pub record: String,
    /// A `choice` of more than [`MENU_AFTER`] choices: drawn as one row
    /// that drops its choices down (a menu), not as a row of segments.
    /// VictiDE's Settings and every look that shows VictiDE's settings read
    /// it, so the same row is drawn the same way everywhere.
    pub menu: bool,
}

/// A choice of more choices than this is a drop-down row ([`Row::menu`]).
pub const MENU_AFTER: usize = 4;

/// One value of a `list` row, or one entry of a `records` row.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Item {
    pub value: Value,
    /// What it is called (a layout's name, a rule's matchers).
    pub label: String,
    /// A line more (a rule's effects).
    pub help: String,
}

impl Row {
    pub(crate) fn new(
        id: impl Into<String>,
        page: Page,
        section: &str,
        kind: &'static str,
        label: impl Into<String>,
    ) -> Row {
        Row {
            id: id.into(),
            page: page.id(),
            section: section.to_owned(),
            kind,
            label: label.into(),
            help: String::new(),
            min: None,
            max: None,
            step: None,
            unit: String::new(),
            decimals: 0,
            choices: Vec::new(),
            value: None,
            shown: String::new(),
            placeholder: String::new(),
            default: None,
            modified: false,
            enabled: true,
            why: String::new(),
            file: "",
            key: String::new(),
            words: "",
            owner: String::new(),
            items: Vec::new(),
            ordered: false,
            add: Vec::new(),
            record: String::new(),
            menu: false,
        }
    }

    /// Says whether it is drawn as a drop-down ([`Row::menu`]), from its
    /// kind and its choices as they are now.
    pub fn settled(mut self) -> Row {
        self.menu = self.kind == "choice" && self.choices.len() > MENU_AFTER;
        self
    }

    /// A row on a page that is not one of [`Page`]'s (a plugin's options).
    pub fn blank(id: impl Into<String>, page: &'static str, section: &str, kind: &'static str, label: &str) -> Row {
        let mut r = Row::new(id, Page::Advanced, section, kind, label);
        r.page = page;
        r
    }

    pub(crate) fn note(page: Page, section: &str, text: impl Into<String>) -> Row {
        let mut r = Row::new(format!("note:{}:{section}", page.id()), page, section, "note", "");
        r.help = text.into();
        r
    }

    fn open(page: Page, part: &'static str, label: &str, help: &str) -> Row {
        let mut r = Row::new(format!("open:{}:{part}", page.id()), page, label, "open", label);
        r.help = help.to_owned();
        r.value = Some(Value::String(page.id().to_owned()));
        r.shown = "Open".into();
        r
    }
}

/// The row of the look (Appearance), without its choices: the program that
/// applies looks (the shell) fills them in.
pub fn look_row_base() -> Row {
    // a choice whose choices are the looks that can be applied (the shell
    // fills them in: it knows which are installed and met)
    let mut r = Row::new("look", Page::Appearance, "Look", "choice", "Look");
    r.help = "The whole setup of the desktop: its style, and for a shell look its own bar and panels".into();
    r.file = file_of(Kind::Victi);
    r.key = "look.id".into();
    r.default = Some(Value::String("victi".into()));
    r
}

/// What the caller knows that the files do not say.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Context {
    /// The name of the shell look applied, if one is (its notes).
    pub shell_look: Option<String>,
    /// What that look has a control of its own for: setting (or part) id,
    /// the look's page (`[shell.owns]`).
    pub owns: BTreeMap<String, String>,
    /// The look applied, when it has options of its own: its id, its name
    /// and its `[options]` (the schema plugins use, `crate::options`):
    /// rows `look:ID:KEY` of Appearance, under the look's name.
    pub look_options: Option<(String, String, crate::options::Schema)>,
    /// The applied look's places and items, when it has them (not a shell
    /// look): rows `arrange:PLACE` of Appearance (`super::arrangement`).
    pub arrange: Option<super::arrangement::ArrangeContext>,
    /// Plugins whose key remaps and keyboard mode the panic combination
    /// (Ctrl+Alt+Shift+Escape) turned off for this session: the shell's
    /// (`msg plugin keys`). Their `pkeys:ID` rows show them off.
    pub keys_dropped: std::collections::BTreeSet<String>,
    /// Plugins whose window thumbnails were stopped for this session from
    /// the bar's screen-sampling item: the shell's (`msg plugin
    /// sampling-stopped`). Their `psample:ID` rows show them off.
    pub sampling_stopped: std::collections::BTreeSet<String>,
}

impl Context {
    /// The applied look's options, from its manifest.
    pub fn with_look_options(mut self, id: &str, name: &str, options: &crate::options::Schema) -> Context {
        self.look_options = (!options.is_empty()).then(|| (id.to_owned(), name.to_owned(), options.clone()));
        self
    }

    /// The owner, schema and key of a look's option row (`look:ID:KEY`):
    /// the applied look's from here, another's from its installed manifest.
    fn look_option(
        &self,
        row_id: &str,
    ) -> Option<Result<(crate::options::Owner, crate::options::Schema, String), String>> {
        let rest = row_id.strip_prefix("look:")?;
        let (id, key) = rest.rsplit_once(':')?;
        match &self.look_options {
            Some((look, name, schema)) if look == id => Some(if schema.contains_key(key) {
                Ok((
                    crate::options::Owner::Look(id.to_owned()),
                    schema.clone(),
                    key.to_owned(),
                ))
            } else {
                Err(format!("{name} has no option {key}"))
            }),
            _ => crate::options::look_option(row_id),
        }
    }

    /// A plugin's or a look's option.
    fn option(&self, row_id: &str) -> Option<Result<(crate::options::Owner, crate::options::Schema, String), String>> {
        crate::options::plugin_option(row_id).or_else(|| self.look_option(row_id))
    }
}

/// The rows of the applied look's own options.
fn look_option_rows(store: &Store, ctx: &Context) -> Vec<Row> {
    let Some((id, name, schema)) = &ctx.look_options else {
        return Vec::new();
    };
    let owner = crate::options::Owner::Look(id.clone());
    let given = crate::options::given(store, &owner);
    crate::options::rows(&owner, schema, given.as_ref(), name)
}

/// The glyph of a page.
pub fn icon(page: Page) -> &'static str {
    match page {
        Page::Appearance => "palette",
        Page::Displays => "display",
        Page::Keyboard => "keyboard",
        Page::Pointer => "mouse",
        Page::Windows => "windows",
        Page::Shortcuts => "keys",
        Page::Rules => "rules",
        Page::Bar => "bar",
        Page::Capture => "camera",
        Page::Widgets => "widgets",
        Page::DefaultApps => "apps",
        Page::Lock => "lock",
        Page::Privacy => "shield",
        Page::Plugins => "plugin",
        Page::Advanced => "code",
        Page::About => "info",
        Page::Network => "wifi",
        Page::Bluetooth => "bluetooth",
    }
}

/// The parts of a page only VictiDE's Settings draws: (part, label, what).
pub fn elsewhere(page: Page) -> &'static [(&'static str, &'static str, &'static str)] {
    match page {
        Page::Appearance => &[(
            "pictures",
            "Pictures that come with VictiDE",
            "Tide, Blinds and Light as tiles, and a picture chosen from a folder",
        )],
        Page::Displays => &[(
            "arrangement",
            "Arrangement",
            "Where each display is, its mode, scale and rotation, the primary one, its own wallpaper, bar and dock",
        )],
        Page::Keyboard => &[(
            "layouts",
            "A layout's variants and other options",
            "The variant of each layout, the compose key and the other xkb options",
        )],
        Page::Windows => &[(
            "structure",
            "Named workspaces and hot corners",
            "Workspaces with a name of their own, and what each corner of the screen does",
        )],
        Page::Shortcuts => &[(
            "editor",
            "Layout switches and the lock screen",
            "A shortcut that goes to one keyboard layout, and how each shortcut works on the lock screen",
        )],
        Page::Rules => &[(
            "rules",
            "Frame rules",
            "Which windows get a frame of metator's, whatever they draw themselves",
        )],
        Page::Bar => &[],
        Page::Widgets => &[(
            "widgets",
            "Desktop widgets",
            "Which widgets are on the desktop, where, and their options",
        )],
        Page::DefaultApps => &[(
            "apps",
            "Default apps",
            "The programs that open links, mail, folders, pictures, music, video, text and the terminal",
        )],
        Page::Lock => &[(
            "power",
            "Power mode",
            "Power saver, balanced or performance (power-profiles-daemon)",
        )],
        Page::Privacy => &[(
            "captures",
            "Screen sharing",
            "What programs share of the screen now, and what they may share again",
        )],
        Page::Network => &[(
            "network",
            "Networks",
            "Wi-Fi, wired connections, VPNs, airplane mode, a connection's details",
        )],
        Page::Bluetooth => &[("devices", "Devices", "Pairing, connecting and forgetting devices")],
        Page::Plugins => &[(
            "plugins",
            "Plugins",
            "Installing a plugin, turning one on (with what it asks), removing one",
        )],
        Page::Advanced => &[(
            "toml",
            "Every key as TOML",
            "Any key of the four files, as victi-config reads it",
        )],
        Page::About => &[("about", "About VictiDE", "Versions, graphics, the settings files")],
        Page::Capture => &[],
        Page::Pointer => &[],
    }
}

/// Every page, in the order of VictiDE's Settings.
pub fn pages(store: &Store, ctx: &Context) -> Vec<PageInfo> {
    Page::ALL
        .into_iter()
        .map(|p| PageInfo {
            id: p.id(),
            title: p.title(),
            subtitle: p.subtitle(),
            icon: icon(p),
            rows: rows(store, p, ctx).len(),
            elsewhere: elsewhere(p).iter().map(|(_, label, _)| *label).collect(),
        })
        .collect()
}

/// The sections of a page's plain settings, in the catalogue's order.
fn sections(page: Page) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for s in catalog::of_page(page) {
        if !out.contains(&s.section) {
            out.push(s.section);
        }
    }
    out
}

/// What a shell look's being applied means for a page, as VictiDE's own
/// Settings says it (the look named, its settings elsewhere).
pub fn look_note(page: Page, name: &str) -> Option<String> {
    Some(match page {
        Page::Bar => format!(
            "{name} (a shell look) draws its own bar, dock and launcher now: the settings on this page are VictiDE's shell's and apply again when it is back (Appearance, Look, Revert). The bar's place and size are set in {name}'s own settings."
        ),
        Page::Windows => format!(
            "Window effects, frames and gaps stay VictiDE's with {name}: they apply as set here, and {name}'s settings show these same settings."
        ),
        Page::Appearance => format!(
            "{name} (a shell look) draws the bar, dock, launcher and panels with its own theme. The wallpaper chosen here is shown by {name}, and its colours follow it. While it takes its colours from the wallpaper, VictiDE's dialogs, the lock screen and the window frames take its accent too; the colours here come back when it goes. Text, cursor and motion settings still apply to VictiDE's own surfaces."
        ),
        _ => return None,
    })
}

/// The same, as the look's own settings say it, where these rows are shown
/// ([`rows`], `victi-shell msg settings rows`): nothing about "its
/// settings", which are these; `None` where there is nothing to add.
pub fn look_note_inside(page: Page, name: &str) -> Option<String> {
    Some(match page {
        Page::Bar => format!(
            "VictiDE's own bar, dock and launcher: {name} draws its own in their place, so these apply again when VictiDE's shell is back (Appearance, Look, Revert). {name}'s bar is set on its Bar page."
        ),
        Page::Windows => {
            format!("Window effects, frames and gaps stay VictiDE's with {name}: they apply as set here.")
        }
        Page::Appearance => format!(
            "{name} draws the bar, dock, launcher and panels with its own theme. The wallpaper chosen here is shown by {name}, and its colours follow it; while they do, VictiDE's dialogs, the lock screen and the window frames take its accent too. The colours here come back when {name} goes. Text, cursor and motion apply to VictiDE's own surfaces."
        ),
        _ => return None,
    })
}

/// The rows of a page: notes, an `open` row for each part only VictiDE's
/// Settings draws, then its plain settings by section and the parts with
/// structure the interface draws (session menu, shortcuts).
pub fn rows(store: &Store, page: Page, ctx: &Context) -> Vec<Row> {
    let mut out = Vec::new();
    if let Some(name) = &ctx.shell_look
        && let Some(n) = look_note_inside(page, name)
    {
        out.push(Row::note(page, "", n));
    }
    // What only VictiDE's Settings draws comes first, where it is seen
    // without scrolling (a display's arrangement), then the lists a page is
    // about first (the keyboard layouts, Add a shortcut, the rules).
    for (part, label, help) in elsewhere(page) {
        out.push(Row::open(page, part, label, help));
    }
    let mut lists = super::lists::rows(store, page);
    if ctx.arrange.is_some() && page == Page::Bar {
        // The bar's modules are places now: arranged with the others.
        lists.retain(|r| !matches!(r.id.as_str(), "bar_left" | "bar_center" | "bar_right"));
        out.push(Row::note(
            page,
            "Bar modules",
            "What the bar shows, and where, is arranged in Appearance, Arrange",
        ));
    }
    let (first, later): (Vec<Row>, Vec<Row>) = lists
        .into_iter()
        .partition(|r| matches!(page, Page::Keyboard | Page::Shortcuts | Page::Rules) || r.section.is_empty());
    out.extend(first);
    if page == Page::Shortcuts {
        out.extend(binding_rows(store));
        out.extend(plugin_key_rows(store));
    }
    if page == Page::Keyboard {
        out.extend(plugin_keys_rows(store, ctx));
    }
    if page == Page::Plugins {
        out.extend(plugin_sampling_rows(store, ctx));
    }
    for section in sections(page) {
        for s in catalog::of_page(page).filter(|s| s.section == section) {
            out.push(setting_row(store, s));
            if s.id == "lock_command" {
                out.extend(session_rows(store, section));
            }
        }
        out.extend(later.iter().filter(|r| r.section == section).cloned());
    }
    out.extend(
        later
            .into_iter()
            .filter(|r| !sections(page).contains(&r.section.as_str())),
    );
    if page == Page::Appearance {
        out.extend(look_option_rows(store, ctx));
        out.extend(super::arrangement::rows(store, ctx));
    }
    out.into_iter().map(|r| owned(r, ctx)).collect()
}

/// The row, with the page of the look that has a control for it.
fn owned(mut r: Row, ctx: &Context) -> Row {
    if let Some(page) = ctx.owns.get(&r.id) {
        r.owner = page.clone();
    }
    r.settled()
}

/// One row by its id, wherever it is.
pub fn row(store: &Store, id: &str, ctx: &Context) -> Option<Row> {
    if id.starts_with("psample:") {
        return plugin_sampling_rows(store, ctx)
            .into_iter()
            .find(|r| r.id == id)
            .map(|r| owned(r, ctx));
    }
    if id.starts_with("pkeys:") {
        return plugin_keys_rows(store, ctx)
            .into_iter()
            .find(|r| r.id == id)
            .map(|r| owned(r, ctx));
    }
    if id.starts_with("pkey:") {
        return plugin_key_rows(store)
            .into_iter()
            .find(|r| r.id == id)
            .map(|r| owned(r, ctx));
    }
    if let Some(found) = ctx.option(id) {
        let (owner, schema, key) = found.ok()?;
        return crate::options::row(store, &owner, &schema, &key).ok();
    }
    if let Some(s) = catalog::setting(id) {
        return Some(owned(setting_row(store, s), ctx));
    }
    // A field of an entry (`rules:2:app_id`): from its entry's page.
    if let Some((page, _)) = id.rsplit_once(':')
        && super::lists::is_record(page)
    {
        return super::lists::record_rows(store, page, &Default::default(), ctx)
            .ok()?
            .into_iter()
            .find(|r| r.id == id);
    }
    Page::ALL
        .into_iter()
        .flat_map(|p| rows(store, p, ctx))
        .find(|r| r.id == id)
}

/// Every row of every page whose value can change, by id (what a change
/// notification compares).
pub fn values(store: &Store, ctx: &Context) -> Vec<(String, String)> {
    Page::ALL
        .into_iter()
        .flat_map(|p| rows(store, p, ctx))
        .filter(|r| !matches!(r.kind, "note" | "open"))
        .map(|r| {
            let v = r.value.as_ref().map_or_else(String::new, |v| v.to_string());
            (r.id, format!("{v}\u{1f}{}\u{1f}{}", r.enabled, r.why))
        })
        .collect()
}

/// A value for a person.
pub fn show(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Integer(i) => i.to_string(),
        Value::Float(f) => {
            let s = format!("{f:.2}");
            s.trim_end_matches('0').trim_end_matches('.').to_owned()
        }
        Value::Boolean(b) => if *b { "on" } else { "off" }.into(),
        Value::Array(a) => a.iter().map(show).collect::<Vec<_>>().join(", "),
        other => other.to_string(),
    }
}

pub(crate) fn file_of(kind: Kind) -> &'static str {
    kind.file_name()
}

/// A plain setting's row.
pub fn setting_row(store: &Store, s: &'static Setting) -> Row {
    let doc = store.doc(s.kind);
    let path = KeyPath::parse(s.key);
    let v = doc.value_at(&path);
    let mut r = Row::new(s.id, s.page, s.section, "text", s.label);
    r.help = s.desc.to_owned();
    r.file = file_of(s.kind);
    r.key = s.key.to_owned();
    r.words = s.words;
    r.default = doc.default_at(&path);
    match &s.ctl {
        Ctl::Toggle => {
            r.kind = "toggle";
            let on = v.as_ref().and_then(Value::as_bool).unwrap_or(false);
            r.shown = if on { "On" } else { "Off" }.into();
        }
        Ctl::Choice(opts) => {
            r.kind = "choice";
            r.choices = opts
                .iter()
                .map(|(v, l)| Choice {
                    value: (*v).to_owned(),
                    label: (*l).to_owned(),
                })
                .collect();
            let cur = v.as_ref().and_then(Value::as_str).unwrap_or("");
            r.shown = opts
                .iter()
                .find(|(k, _)| *k == cur)
                .map_or(cur.to_owned(), |(_, l)| (*l).to_owned());
        }
        Ctl::Int {
            min,
            max,
            step,
            unit,
            presets,
            slider,
        } => {
            r.kind = if *slider { "slider" } else { "number" };
            r.min = Some(*min as f64);
            r.max = Some(*max as f64);
            r.step = Some(*step as f64);
            r.unit = (*unit).to_owned();
            r.choices = presets
                .iter()
                .map(|(v, l)| Choice {
                    value: v.to_string(),
                    label: (*l).to_owned(),
                })
                .collect();
            let n = v.as_ref().and_then(Value::as_integer);
            r.shown = match n {
                None => "Not set".to_owned(),
                Some(n) => presets
                    .iter()
                    .find(|(p, _)| *p == n)
                    .map_or_else(|| format!("{n}{unit}"), |(_, l)| (*l).to_owned()),
            };
        }
        Ctl::Float {
            min,
            max,
            step,
            decimals,
            unit,
            slider,
        } => {
            r.kind = if *slider { "slider" } else { "number" };
            r.min = Some(*min);
            r.max = Some(*max);
            r.step = Some(*step);
            r.unit = (*unit).to_owned();
            r.decimals = *decimals;
            let f = v
                .as_ref()
                .and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64)))
                .unwrap_or(*min);
            r.shown = format!("{f:.decimals$}{unit}", decimals = *decimals);
        }
        Ctl::Text { placeholder } => {
            r.kind = "text";
            r.placeholder = (*placeholder).to_owned();
            r.shown = v.as_ref().and_then(Value::as_str).unwrap_or("").to_owned();
            if r.shown.is_empty() {
                r.shown = empty_means(s.id).to_owned();
            }
        }
        Ctl::Words { placeholder } => {
            r.kind = "words";
            r.placeholder = (*placeholder).to_owned();
            let w: Vec<String> = v
                .as_ref()
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect())
                .unwrap_or_default();
            r.shown = super::words::join_words(&w);
            if r.shown.is_empty() {
                r.shown = empty_means(s.id).to_owned();
            }
        }
        Ctl::Color => {
            r.kind = "colour";
            r.shown = v.as_ref().and_then(Value::as_str).unwrap_or("").to_owned();
        }
    }
    r.modified = doc.sets(&path) && v != r.default;
    r.value = v;
    if let Some(e) = &doc.error {
        r.enabled = false;
        r.why = format!("{} has an error: {}", file_of(s.kind), e.message);
    }
    if let Some((_, why)) = UNREAD.iter().find(|(id, _)| *id == s.id) {
        r.enabled = false;
        r.why = (*why).to_owned();
    }
    // The wallpaper's rows that do not apply to its kind are off, as on the page.
    if let Parsed::Shell(shell) = &store.doc(Kind::Shell).value {
        let mode = shell.wallpaper.mode;
        let picture = matches!(mode, crate::WallpaperMode::Default | crate::WallpaperMode::Picture);
        let off = match s.id {
            "wp_fit" | "wp_background" => !picture,
            "wp_color" => mode != crate::WallpaperMode::Color,
            _ => false,
        };
        if off && r.enabled {
            r.enabled = false;
            r.why = "Not for this kind of wallpaper".into();
        }
    }
    r.settled()
}

/// The session menu's actions offered, each a switch (after its command).
fn session_rows(store: &Store, section: &str) -> Vec<Row> {
    let doc = store.doc(Kind::Shell);
    let have = session_actions(doc);
    SESSION_ACTIONS
        .iter()
        .enumerate()
        .map(|(k, (name, label))| {
            let on = have.iter().any(|h| h == name);
            let mut r = Row::new(
                format!("session_action:{name}"),
                Page::Lock,
                section,
                "toggle",
                format!("Offer “{label}”"),
            );
            r.value = Some(Value::Boolean(on));
            r.default = Some(Value::Boolean(true));
            r.shown = if on { "On" } else { "Off" }.into();
            r.modified = !on;
            r.file = file_of(Kind::Shell);
            r.key = "session.actions".into();
            if k == 0 {
                r.help = "Those left out are dimmed in the menu".into();
            }
            if let Some(e) = &doc.error {
                r.enabled = false;
                r.why = format!("shell.toml has an error: {}", e.message);
            }
            r
        })
        .collect()
}

fn session_actions(doc: &Doc) -> Vec<String> {
    doc.value_at(&KeyPath::parse("session.actions"))
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect()
}

/// The session menu with `name` offered or not, in the menu's order.
pub fn session_actions_op(doc: &Doc, name: &str, on: bool) -> Op {
    let have = session_actions(doc);
    let list: Vec<Value> = SESSION_ACTIONS
        .iter()
        .filter(|(n, _)| if *n == name { on } else { have.iter().any(|h| h == n) })
        .map(|(n, _)| Value::String((*n).to_owned()))
        .collect();
    Op::Set(KeyPath::parse("session.actions"), Value::Array(list))
}

// ── shortcuts ───────────────────────────────────────────────────────────

/// A list of the file's value, as TOML tables (bindings, rules…).
pub fn list(doc: &Doc, key: &str) -> Vec<Value> {
    doc.value_at(&KeyPath::parse(key))
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
}

/// The default list at `key`.
/// What a text setting left empty means, as its row shows it (an empty
/// box says nothing: "is it broken, or off?").
pub fn empty_means(id: &str) -> &'static str {
    match id {
        "gpu" => "Automatic",
        "effects_shader" | "updates_aur" => "None",
        "shader_open" | "shader_close" | "shader_resize" => "Built in",
        "wp_background" => "The picture's colour",
        "kb_model" => "Default (pc105)",
        "terminal" => "The default terminal",
        "state_file" => "This session only",
        "shot_folder" => "Pictures/Screenshots",
        "cursor_theme" => "Default",
        "font" => "Default",
        _ => "Not set",
    }
}

pub fn default_list(kind: Kind, key: &str) -> Vec<Value> {
    lookup(&defaults(kind).to_value(), &KeyPath::parse(key))
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
}

/// A binding's switches, which are not what it does.
pub const SWITCH_KEYS: [&str; 3] = ["repeat", "allow_when_locked", "allow_inhibiting"];

/// A binding without its chord and its switches: what it does.
pub fn binding_what(b: &Value) -> Value {
    let mut t = b.as_table().cloned().unwrap_or_default();
    t.remove("chord");
    for k in SWITCH_KEYS {
        t.remove(k);
    }
    Value::Table(t)
}

/// Which default each binding of the list is (an index into the defaults),
/// `None` for one the person added. Several defaults may do one thing
/// (Print and Super+Shift+S take a screenshot of an area): a binding is the
/// default that does the same with the same keys, else the first one doing
/// the same that no other binding is; so one default never stands for two
/// bindings, and a binding added beside the defaults is nobody's.
pub fn defaults_of(bindings: &[Value], defaults: &[Value]) -> Vec<Option<usize>> {
    let mut of = vec![None; bindings.len()];
    let mut taken = vec![false; defaults.len()];
    for (i, b) in bindings.iter().enumerate() {
        let what = binding_what(b);
        if let Some(k) = (0..defaults.len())
            .find(|&k| !taken[k] && defaults[k].get("chord") == b.get("chord") && binding_what(&defaults[k]) == what)
        {
            taken[k] = true;
            of[i] = Some(k);
        }
    }
    for (i, b) in bindings.iter().enumerate() {
        if of[i].is_some() {
            continue;
        }
        let what = binding_what(b);
        if let Some(k) = (0..defaults.len()).find(|&k| !taken[k] && binding_what(&defaults[k]) == what) {
            taken[k] = true;
            of[i] = Some(k);
        }
    }
    of
}

/// The default bindings the effective list leaves out (indices into the
/// defaults): those no binding of the list is ([`defaults_of`]).
pub fn unbound(doc: &Doc) -> Vec<usize> {
    let defaults = default_list(Kind::Metator, "bindings");
    let mut kept = vec![false; defaults.len()];
    for k in defaults_of(&list(doc, "bindings"), &defaults).into_iter().flatten() {
        kept[k] = true;
    }
    (0..defaults.len()).filter(|&k| !kept[k]).collect()
}

/// A table's keys in the order a binding is written.
pub fn ordered(t: &Value) -> Vec<(String, Value)> {
    const FIRST: [&str; 5] = ["chord", "action", "command", "workspace", "layout"];
    let mut out = Vec::new();
    let Some(t) = t.as_table() else { return out };
    for k in FIRST {
        if let Some(v) = t.get(k) {
            out.push((k.to_owned(), v.clone()));
        }
    }
    for (k, v) in t {
        if !FIRST.contains(&k.as_str()) {
            out.push((k.clone(), v.clone()));
        }
    }
    out
}

/// `op` on the `key` list (`bindings`, `pointer_bindings`), after writing
/// the default list into the file when the file has none: a list there
/// replaces all the defaults, so a change of one entry writes them all.
pub fn with_list(doc: &Doc, key: &str, op: Op) -> Op {
    // A list in the file replaces every default (metator has no way to add
    // to the defaults), so the first change of one entry writes the default
    // list first: in a new file too, which starts with nothing but its
    // header.
    if doc.sets(&KeyPath::parse(key)) {
        return op;
    }
    let mut ops = Vec::new();
    for (n, d) in default_list(Kind::Metator, key).iter().enumerate() {
        let comment = (n == 0).then(|| {
            format!("Written by Settings: a [[{key}]] list replaces every default, so the whole list is here.")
        });
        ops.push(Op::Push(KeyPath::parse(key), ordered(d), comment));
    }
    ops.push(op);
    Op::Many(ops)
}

/// The names of the keyboard layouts, as the shortcuts that switch them
/// say them (the codes, when nothing better is known here).
pub(crate) fn layout_codes(store: &Store) -> Vec<String> {
    match &store.doc(Kind::Limen).value {
        Parsed::Limen(l) => l
            .input
            .keyboard
            .layout
            .split(',')
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

/// The shortcuts: one row each, by group, then the defaults the list leaves
/// out ("Not set").
fn binding_rows(store: &Store) -> Vec<Row> {
    let doc = store.doc(Kind::Metator);
    let bindings = list(doc, "bindings");
    let defaults = default_list(Kind::Metator, "bindings");
    let layouts = layout_codes(store);
    let unbound = unbound(doc);
    let of = defaults_of(&bindings, &defaults);
    let mut out = Vec::new();
    for group in super::actions::GROUPS {
        for (i, b) in bindings.iter().enumerate() {
            if super::actions::group_of(b) != *group {
                continue;
            }
            let chord = b.get("chord").and_then(Value::as_str).unwrap_or("");
            let mut r = Row::new(
                format!("bind:{i}"),
                Page::Shortcuts,
                group,
                "binding",
                super::actions::label_in(b, &layouts),
            );
            r.value = Some(Value::String(chord.to_owned()));
            r.shown = keycaps(chord);
            r.file = file_of(Kind::Metator);
            r.key = format!("bindings[{i}].chord");
            r.record = format!("bindings:{i}");
            // Not the default: other keys or switches than its default's,
            // or a shortcut the person added (no default at all).
            let default = of[i].map(|k| &defaults[k]);
            r.default = default.and_then(|d| d.get("chord").cloned());
            r.modified = default
                .is_none_or(|d| d.get("chord") != b.get("chord") || SWITCH_KEYS.iter().any(|k| b.get(*k) != d.get(*k)));
            out.push(r);
        }
        for k in &unbound {
            let d = &defaults[*k];
            if super::actions::group_of(d) != *group {
                continue;
            }
            let chord = d.get("chord").and_then(Value::as_str).unwrap_or("");
            let mut r = Row::new(
                format!("unbound:{k}"),
                Page::Shortcuts,
                group,
                "binding",
                super::actions::label_in(d, &layouts),
            );
            r.shown = "Not set".into();
            r.help = format!("Default {}", keycaps(chord));
            r.default = d.get("chord").cloned();
            r.modified = true;
            r.file = file_of(Kind::Metator);
            r.key = "bindings".into();
            out.push(r);
        }
    }
    if let Some(e) = &doc.error {
        for r in &mut out {
            r.enabled = false;
            r.why = format!("metator.toml has an error: {}", e.message);
        }
    }
    out
}

/// The enabled plugins' shortcuts (`plugin::keys`), under "Plugins": each
/// with the plugin's name, its key or "Not set" and why (taken by another
/// shortcut, removed, none proposed). Its keys go to `[plugins.keys.ID]` of
/// victi.toml (`set_binding` with a `pkey:ID:ACTION` row).
pub fn plugin_key_rows(store: &Store) -> Vec<Row> {
    let cfg: crate::PluginsConfig = store
        .doc(Kind::Victi)
        .value_at(&KeyPath::parse("plugins"))
        .and_then(|v| v.try_into().ok())
        .unwrap_or_default();
    let found: Vec<crate::plugin::Plugin> = cfg
        .enabled
        .iter()
        .filter_map(|id| crate::plugin::find(id).ok())
        .collect();
    let parts: Vec<(&str, &crate::plugin::keys::KeysPart)> = found.iter().map(|p| (p.id(), &p.manifest.keys)).collect();
    let taken: Vec<(crate::Chord, String)> = effective_chords(store.doc(Kind::Metator))
        .into_iter()
        .map(|c| (c, "another shortcut's".to_owned()))
        .collect();
    let mut out = Vec::new();
    for b in crate::plugin::keys::effective(parts, &cfg.keys, &taken) {
        let name = found
            .iter()
            .find(|p| p.id() == b.plugin)
            .map_or(b.plugin.clone(), |p| p.manifest.plugin.name.clone());
        let mut r = Row::new(
            format!("pkey:{}:{}", b.plugin, b.action),
            Page::Shortcuts,
            "Plugins",
            "binding",
            format!("{} ({name})", b.label),
        );
        r.value = Some(Value::String(b.chord.clone().unwrap_or_default()));
        r.shown = b.chord.as_deref().map_or_else(|| "Not set".to_owned(), keycaps);
        r.help = b.note.clone();
        r.default = b.proposed.clone().map(Value::String);
        r.modified = cfg.keys.get(&b.plugin).is_some_and(|m| m.contains_key(&b.action));
        r.file = file_of(Kind::Victi);
        r.key = format!("plugins.keys.{}.{}", b.plugin, b.action);
        out.push(r);
    }
    out
}

/// The enabled plugins that remap keys or have a keyboard mode (Keyboard,
/// "Plugins' keys"): a switch each, on unless turned off here
/// (`[plugins] keys_off` of victi.toml) or for the session by the panic
/// combination (`ctx.keys_dropped`). Off, the plugin keeps running; its
/// remaps and its mode do not.
pub fn plugin_keys_rows(store: &Store, ctx: &Context) -> Vec<Row> {
    let cfg: crate::PluginsConfig = store
        .doc(Kind::Victi)
        .value_at(&KeyPath::parse("plugins"))
        .and_then(|v| v.try_into().ok())
        .unwrap_or_default();
    let mut out = Vec::new();
    for id in &cfg.enabled {
        let Ok(p) = crate::plugin::find(id) else {
            continue;
        };
        let perms = &p.manifest.permissions;
        let keys = &p.manifest.keys;
        let remaps = perms.remap_keys && !keys.remap.is_empty();
        let mode = perms.keyboard_mode && keys.mode.is_some();
        if !remaps && !mode {
            continue;
        }
        let name = &p.manifest.plugin.name;
        let what = match (remaps, mode) {
            (true, true) => "key remaps and keyboard mode",
            (true, false) => "key remaps",
            _ => "keyboard mode",
        };
        let mut r = Row::new(
            format!("pkeys:{id}"),
            Page::Keyboard,
            "Plugins' keys",
            "toggle",
            format!("{name}: {what}"),
        );
        let off = cfg.keys_off(id);
        let dropped = ctx.keys_dropped.contains(id);
        let mut help = Vec::new();
        if remaps {
            let n = keys.remap.len();
            help.push(format!(
                "{n} key{} remapped{}",
                if n == 1 { "" } else { "s" },
                if keys.layers.is_empty() {
                    String::new()
                } else {
                    format!(
                        ", {} layer{} more",
                        keys.layers.len(),
                        if keys.layers.len() == 1 { "" } else { "s" }
                    )
                }
            ));
        }
        if dropped && !off {
            help.push(format!(
                "off for this session: {} was pressed",
                crate::plugin::keys::PANIC
            ));
        } else if !off {
            help.push(format!("{} turns it off for the session", crate::plugin::keys::PANIC));
        }
        r.help = help.join(" · ");
        r.value = Some(Value::Boolean(!off && !dropped));
        r.shown = if !off && !dropped { "On" } else { "Off" }.into();
        r.default = Some(Value::Boolean(true));
        r.modified = off;
        r.file = file_of(Kind::Victi);
        r.key = "plugins.keys_off".into();
        r.words = "remap keys keyboard mode plugin panic";
        out.push(r);
    }
    out
}

/// The enabled plugins that can see the screen (Plugins, "Screen
/// sampling"): a switch each, on unless stopped for this session from the
/// bar's screen-sampling item (`ctx.sampling_stopped`). Nothing is kept in
/// a file: a stop lasts the session, and turning the switch on (the shell
/// is told, `msg plugin sampling-on ID`) lets the plugin again.
pub fn plugin_sampling_rows(store: &Store, ctx: &Context) -> Vec<Row> {
    let cfg: crate::PluginsConfig = store
        .doc(Kind::Victi)
        .value_at(&KeyPath::parse("plugins"))
        .and_then(|v| v.try_into().ok())
        .unwrap_or_default();
    let mut out = Vec::new();
    for id in &cfg.enabled {
        let Ok(p) = crate::plugin::find(id) else {
            continue;
        };
        if !p.manifest.permissions.window_thumbnails {
            continue;
        }
        let name = &p.manifest.plugin.name;
        let mut r = Row::new(
            format!("psample:{id}"),
            Page::Plugins,
            "Screen sampling",
            "toggle",
            format!("{name}: window thumbnails"),
        );
        let stopped = ctx.sampling_stopped.contains(id);
        r.help = if stopped {
            "Off for this session: stopped from the bar. On lets it show live pictures of your windows again".into()
        } else {
            "Shows live pictures of your windows in its popup; the bar's screen-sampling item stops it for the session"
                .into()
        };
        r.value = Some(Value::Boolean(!stopped));
        r.shown = if stopped { "Off" } else { "On" }.into();
        r.default = Some(Value::Boolean(true));
        r.modified = stopped;
        r.words = "screen sampling thumbnails windows pictures plugin stop privacy";
        out.push(r);
    }
    out
}

/// A plugin's screen sampling on or off for the session: nothing is
/// written; the caller (the shell, or Settings through it) stops it or
/// lets it again.
fn set_plugin_sampling(store: &mut Store, id: &str, text: &str, ctx: &Context) -> Result<Row, String> {
    let plugin = id.strip_prefix("psample:").ok_or_else(|| format!("no row {id}"))?;
    if !plugin_sampling_rows(store, ctx).iter().any(|r| r.id == id) {
        return Err(format!("no row {id}: {plugin} is not on, or cannot see the screen"));
    }
    let on = match text.trim().to_ascii_lowercase().as_str() {
        "on" | "true" | "yes" | "1" => true,
        "off" | "false" | "no" | "0" => false,
        t => return Err(format!("“{t}” is not on or off")),
    };
    let mut ctx = ctx.clone();
    if on {
        ctx.sampling_stopped.remove(plugin);
    } else {
        ctx.sampling_stopped.insert(plugin.to_owned());
    }
    row(store, id, &ctx).ok_or_else(|| format!("no row {id}"))
}

/// A plugin's keys turned on or off (`[plugins] keys_off`). Turning them
/// on also ends what the panic combination did for that plugin, which the
/// caller (the shell) does: this writes only the file.
fn set_plugin_keys(store: &mut Store, id: &str, text: &str, ctx: &Context) -> Result<Row, String> {
    let plugin = id.strip_prefix("pkeys:").ok_or_else(|| format!("no row {id}"))?;
    if !plugin_keys_rows(store, ctx).iter().any(|r| r.id == id) {
        return Err(format!(
            "no row {id}: {plugin} is not on, or neither remaps keys nor has a keyboard mode"
        ));
    }
    let on = match text.trim().to_ascii_lowercase().as_str() {
        "on" | "true" | "yes" | "1" => true,
        "off" | "false" | "no" | "0" => false,
        t => return Err(format!("“{t}” is not on or off")),
    };
    store.doc_mut(Kind::Victi).reload();
    let cfg: crate::PluginsConfig = store
        .doc(Kind::Victi)
        .value_at(&KeyPath::parse("plugins"))
        .and_then(|v| v.try_into().ok())
        .unwrap_or_default();
    let mut off = cfg.keys_off.clone();
    if on {
        off.retain(|x| x != plugin);
    } else if !off.iter().any(|x| x == plugin) {
        off.push(plugin.to_owned());
    }
    let path = KeyPath::parse("plugins").join("keys_off");
    let op = if off.is_empty() {
        Op::Remove(path)
    } else {
        Op::Set(path, Value::Array(off.into_iter().map(Value::String).collect()))
    };
    let mut ctx = ctx.clone();
    if on {
        ctx.keys_dropped.remove(plugin);
    }
    store
        .apply(
            Kind::Victi,
            &op,
            &format!("{plugin}'s keys: {}", if on { "on" } else { "off" }),
        )
        .map_err(|r| refused(Kind::Victi, r))?;
    row(store, id, &ctx).ok_or_else(|| "the switch was not written".into())
}

/// The chords metator.toml binds (its defaults where it has no list).
fn effective_chords(doc: &Doc) -> Vec<crate::Chord> {
    list(doc, "bindings")
        .iter()
        .filter_map(|b| b.get("chord").and_then(Value::as_str).and_then(|c| c.parse().ok()))
        .collect()
}

/// A plugin's shortcut given new keys, or removed (empty): kept in
/// `[plugins.keys.ID]`. Keys another shortcut has, or the session keeps,
/// are refused.
fn set_plugin_key(store: &mut Store, id: &str, text: &str, ctx: &Context) -> Result<Row, String> {
    let rest = id.strip_prefix("pkey:").ok_or_else(|| format!("no row {id}"))?;
    let (plugin, action) = rest.rsplit_once(':').ok_or_else(|| format!("no row {id}"))?;
    let p = crate::plugin::find(plugin)?;
    let a = p
        .manifest
        .keys
        .action(action)
        .ok_or_else(|| format!("{plugin} has no shortcut {action}"))?;
    let t = text.trim();
    let value = if t.is_empty() {
        String::new()
    } else {
        let chord = crate::plugin::keys::shortcut(t)?;
        if effective_chords(store.doc(Kind::Metator)).contains(&chord) {
            return Err(format!(
                "conflict: {} is already another shortcut's",
                keycaps(&chord.to_string())
            ));
        }
        chord.to_string()
    };
    store.doc_mut(Kind::Victi).reload();
    let path = KeyPath::parse("plugins").join("keys").join(plugin).join(action);
    let what = if value.is_empty() {
        "removed".to_owned()
    } else {
        keycaps(&value)
    };
    store
        .apply(
            Kind::Victi,
            &Op::Set(path, Value::String(value)),
            &format!("{}: {what}", a.label),
        )
        .map_err(|r| refused(Kind::Victi, r))?;
    row(store, id, ctx).ok_or_else(|| "the shortcut was not written".into())
}

/// Which binding of the effective list has `chord`, but `not` (the one
/// being changed).
pub fn chord_taken(doc: &Doc, chord: &str, not: Option<usize>) -> Option<usize> {
    list(doc, "bindings")
        .iter()
        .enumerate()
        .find(|(i, b)| Some(*i) != not && b.get("chord").and_then(Value::as_str) == Some(chord))
        .map(|(i, _)| i)
}

// ── changing a value ────────────────────────────────────────────────────

/// What `text` means for a plain setting: the value to write, or `None` for
/// "take the default" (an empty optional text, an empty command). The same
/// reading as the window's field; no range is checked here.
pub fn parse(s: &Setting, text: &str, optional: bool) -> Result<Option<Value>, String> {
    let t = text.trim();
    Ok(match &s.ctl {
        Ctl::Text { .. } if t.is_empty() && optional => None,
        Ctl::Text { .. } => Some(Value::String(text.to_owned())),
        Ctl::Words { .. } => {
            let w = super::words::words(text);
            if w.is_empty() {
                None
            } else {
                Some(Value::Array(w.into_iter().map(Value::String).collect()))
            }
        }
        Ctl::Int { .. } if t.is_empty() => None,
        Ctl::Int { .. } => match t
            .trim_end_matches(|c: char| c.is_alphabetic() || c == ' ' || c == '/')
            .parse::<i64>()
        {
            Ok(n) => Some(Value::Integer(n)),
            Err(_) => return Err(format!("“{t}” is not a whole number")),
        },
        Ctl::Float { .. } if t.is_empty() => None,
        Ctl::Float { .. } => match t
            .replace(',', ".")
            .trim_end_matches(|c: char| c.is_alphabetic() || c == ' ' || c == '×')
            .parse::<f64>()
        {
            Ok(f) => Some(Value::Float(f)),
            Err(_) => return Err(format!("“{t}” is not a number")),
        },
        Ctl::Toggle => Some(Value::Boolean(match t.to_ascii_lowercase().as_str() {
            "on" | "true" | "yes" | "1" => true,
            "off" | "false" | "no" | "0" => false,
            _ => return Err(format!("“{t}” is not on or off")),
        })),
        Ctl::Choice(opts) => {
            let low = t.to_lowercase();
            match opts
                .iter()
                .find(|(v, l)| *v == t || v.to_lowercase() == low || l.to_lowercase() == low)
            {
                Some((v, _)) => Some(Value::String((*v).to_owned())),
                None => {
                    return Err(format!(
                        "“{t}” is not one of {}",
                        opts.iter().map(|(v, _)| *v).collect::<Vec<_>>().join(", ")
                    ));
                }
            }
        }
        Ctl::Color => {
            let hex = t.trim_start_matches('#').to_lowercase();
            if !(hex.len() == 6 || hex.len() == 8) || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(format!("“{t}” is not a colour #rrggbb"));
            }
            Some(Value::String(format!("#{hex}")))
        }
    })
}

/// `v` rounded to `step` and kept to `decimals`.
pub fn round_to(v: f64, step: f64, decimals: usize) -> f64 {
    let r = (v / step).round() * step;
    let k = 10f64.powi(decimals as i32 + 1);
    (r * k).round() / k
}

/// The value held to the setting's range and step, or why not: a number
/// outside the range is refused, one between two steps is put on the
/// nearer (as the window's slider does).
pub fn in_range(s: &Setting, v: Value) -> Result<Value, String> {
    match (&s.ctl, v) {
        (
            Ctl::Int {
                min, max, step, unit, ..
            },
            Value::Integer(n),
        ) => {
            if n < *min || n > *max {
                return Err(format!("{} must be from {min}{unit} to {max}{unit}", s.label));
            }
            let n = ((n - min) as f64 / *step as f64).round() as i64 * step + min;
            Ok(Value::Integer(n.clamp(*min, *max)))
        }
        (
            Ctl::Float {
                min,
                max,
                step,
                decimals,
                unit,
                ..
            },
            Value::Float(f),
        ) => {
            if !f.is_finite() || f < *min - 1e-9 || f > *max + 1e-9 {
                return Err(format!("{} must be from {min}{unit} to {max}{unit}", s.label));
            }
            Ok(Value::Float(round_to(f, *step, *decimals).clamp(*min, *max)))
        }
        (_, v) => Ok(v),
    }
}

/// What `metator.toml` itself says at `key` (not what victi-config makes
/// of it), as a string.
fn literal(doc: &Doc, key: &str) -> Option<String> {
    let table: toml::Table = doc.text.as_deref()?.parse().ok()?;
    lookup(&Value::Table(table), &KeyPath::parse(key)).and_then(|v| v.as_str().map(str::to_owned))
}

/// The arrangement: `mode` written, and with it `[layout] default` where the
/// file would otherwise be read another way: one that says `"columns"` (an
/// older file's; the tiling layout victi-config reads it as is written
/// instead), and for tiling mode one that says none (`mode = "tiling"`
/// without a tiling layout is an older file's scrolling). So the file says
/// what was chosen, and `[layout] default` is always a tiling layout.
pub fn mode_op(doc: &Doc, mode: &str) -> Op {
    let s = |x: &str| Value::String(x.to_owned());
    let mut ops = vec![Op::Set(KeyPath::parse("mode"), s(mode))];
    let written = literal(doc, "layout.default");
    if (written.as_deref() == Some("columns") || (mode == "tiling" && written.is_none()))
        && let Parsed::Metator(m) = &doc.value
    {
        ops.push(Op::Set(KeyPath::parse("layout.default"), s(m.layout.default.name())));
    }
    Op::Many(ops)
}

/// The name of a mode, as the window says it.
pub fn mode_name(mode: &str) -> &str {
    MODES.iter().find(|(v, _, _)| *v == mode).map_or(mode, |(_, n, _)| n)
}

/// The tiling layout of new workspaces, with `mode` written as it is read
/// now where the file says it otherwise (or not at all): a tiling layout
/// written into an older file would otherwise make its scrolling tiling.
pub fn tiling_default_op(doc: &Doc, layout: &str) -> Op {
    let s = |x: &str| Value::String(x.to_owned());
    let mut ops = vec![Op::Set(KeyPath::parse("layout.default"), s(layout))];
    if let Parsed::Metator(m) = &doc.value
        && literal(doc, "mode").as_deref() != Some(m.mode.name())
    {
        ops.push(Op::Set(KeyPath::parse("mode"), s(m.mode.name())));
    }
    Op::Many(ops)
}

/// The operation that sets a plain setting to `v`, as the window writes it.
pub fn set_op(store: &Store, s: &Setting, v: Value) -> Result<Op, String> {
    let doc = store.doc(s.kind);
    match (s.id, v.as_str()) {
        ("wm_mode", Some(mode)) => return Ok(mode_op(doc, mode)),
        ("layout_default", Some(layout)) => return Ok(tiling_default_op(doc, layout)),
        ("wp_mode", Some("picture")) => {
            if let Parsed::Shell(sh) = &store.doc(Kind::Shell).value
                && sh.wallpaper.path.trim().is_empty()
            {
                return Err("choose the picture first (Wallpaper: Picture file)".into());
            }
        }
        _ => {}
    }
    Ok(Op::Set(KeyPath::parse(s.key), v))
}

pub(crate) fn refused(kind: Kind, r: Refused) -> String {
    match r {
        Refused::Changed => format!("{} changed on disk meanwhile; read again, try again", kind.file_name()),
        Refused::Broken(e) => format!("{} has an error: {}", kind.file_name(), e.message),
        other => other.message(),
    }
}

/// What a change is called, for undo and the log (`Style: light`).
pub fn what(s: &Setting, v: &Value) -> String {
    match (s.id, v.as_str()) {
        ("wm_mode", Some(m)) => format!("Window arrangement: {}", mode_name(m)),
        _ => format!("{}: {}", s.label, show(v)),
    }
}

/// Sets the row `id` from `text`, as VictiDE's Settings would: read, held
/// to its range or choices, validated, written. Answers the row as it now is.
pub fn set(store: &mut Store, id: &str, text: &str, ctx: &Context) -> Result<Row, String> {
    if let Some(found) = ctx.option(id) {
        let (owner, schema, key) = found?;
        return crate::options::set(store, &owner, &schema, &key, text);
    }
    if let Some(rest) = id.strip_prefix("session_action:") {
        let Some((name, _)) = SESSION_ACTIONS.iter().find(|(n, _)| *n == rest) else {
            return Err(format!("no session action {rest}"));
        };
        let on = match text.trim().to_ascii_lowercase().as_str() {
            "on" | "true" | "yes" | "1" => true,
            "off" | "false" | "no" | "0" => false,
            t => return Err(format!("“{t}” is not on or off")),
        };
        store.doc_mut(Kind::Shell).reload();
        let op = session_actions_op(store.doc(Kind::Shell), name, on);
        store
            .apply(Kind::Shell, &op, &format!("Session menu: {name}"))
            .map_err(|r| refused(Kind::Shell, r))?;
        return row(store, id, ctx).ok_or_else(|| format!("no row {id}"));
    }
    if id.starts_with("bind:") || id.starts_with("unbound:") || id.starts_with("pkey:") {
        return set_binding(store, id, text, false, ctx);
    }
    if id.starts_with("pkeys:") {
        return set_plugin_keys(store, id, text, ctx);
    }
    if id.starts_with("psample:") {
        return set_plugin_sampling(store, id, text, ctx);
    }
    if let Some(r) = super::lists::set(store, id, text) {
        r?;
        return row(store, id, ctx).ok_or_else(|| format!("no row {id}"));
    }
    let s = catalog::setting(id).ok_or_else(|| format!("no setting {id}"))?;
    if let Some((_, why)) = UNREAD.iter().find(|(u, _)| *u == s.id) {
        return Err(format!("{}: {why}", s.label));
    }
    store.doc_mut(s.kind).reload();
    let path = KeyPath::parse(s.key);
    let optional = store.doc(s.kind).default_at(&path).is_none();
    let op = match parse(s, text, optional)? {
        Some(v) => {
            let v = in_range(s, v)?;
            let w = what(s, &v);
            (set_op(store, s, v)?, w)
        }
        None => (Op::Remove(path), format!("{}: default", s.label)),
    };
    store.apply(s.kind, &op.0, &op.1).map_err(|r| refused(s.kind, r))?;
    Ok(owned(setting_row(store, s), ctx))
}

/// Puts the row `id` back to its default (the key leaves the file).
pub fn reset(store: &mut Store, id: &str, ctx: &Context) -> Result<Row, String> {
    if super::arrangement::is_arrange(id) {
        super::arrangement::reset(store, ctx, id)?;
        let first = if id == "arrange" { "arrange:hidden" } else { id };
        return row(store, first, ctx).ok_or_else(|| format!("no row {first}"));
    }
    if let Some(found) = ctx.option(id) {
        let (owner, schema, key) = found?;
        return crate::options::reset(store, &owner, &schema, &key);
    }
    if let Some(name) = id.strip_prefix("session_action:") {
        return set(store, id, "on", ctx).map_err(|e| e.replace("session action", name));
    }
    if id.starts_with("pkeys:") || id.starts_with("psample:") {
        return set(store, id, "on", ctx);
    }
    // A plugin's shortcut: back to the key it proposes.
    if let Some((plugin, action)) = id.strip_prefix("pkey:").and_then(|r| r.rsplit_once(':')) {
        store.doc_mut(Kind::Victi).reload();
        let path = KeyPath::parse("plugins").join("keys").join(plugin).join(action);
        if store.doc(Kind::Victi).sets(&path) {
            store
                .apply(
                    Kind::Victi,
                    &Op::Remove(path),
                    &format!("{action}: the plugin's own key"),
                )
                .map_err(|r| refused(Kind::Victi, r))?;
        }
        return row(store, id, ctx).ok_or_else(|| format!("no row {id}"));
    }
    if id.starts_with("bind:") || id.starts_with("unbound:") {
        let r = row(store, id, ctx).ok_or_else(|| format!("no row {id}"))?;
        let Some(Value::String(d)) = r.default else {
            // A shortcut the person added: the defaults are without it.
            if id.starts_with("bind:") {
                return set_binding(store, id, "", true, ctx);
            }
            return Err(format!("{}: no default keys", r.label));
        };
        return set_binding(store, id, &d, true, ctx);
    }
    if let Some(r) = super::lists::reset(store, id) {
        r?;
        return row(store, id, ctx).ok_or_else(|| format!("no row {id}"));
    }
    if let Some((page, _)) = id.rsplit_once(':')
        && super::lists::is_record(page)
    {
        return set(store, id, "", ctx);
    }
    let s = catalog::setting(id).ok_or_else(|| format!("no setting {id}"))?;
    store.doc_mut(s.kind).reload();
    let path = KeyPath::parse(s.key);
    if store.doc(s.kind).sets(&path) {
        store
            .apply(s.kind, &Op::Remove(path), &format!("{}: default", s.label))
            .map_err(|r| refused(s.kind, r))?;
    }
    Ok(owned(setting_row(store, s), ctx))
}

/// A shortcut given new keys (`bind:N`), or a default the list leaves out
/// bound again (`unbound:K`). Keys another shortcut has are refused, saying
/// which, unless `take`: then that one loses them, as in the window.
/// Empty keys take the shortcut out of the list.
pub fn set_binding(store: &mut Store, id: &str, text: &str, take: bool, ctx: &Context) -> Result<Row, String> {
    if id.starts_with("pkey:") {
        return set_plugin_key(store, id, text, ctx);
    }
    store.doc_mut(Kind::Metator).reload();
    let doc = store.doc(Kind::Metator);
    let p = KeyPath::parse;
    let bindings = list(doc, "bindings");
    let t = text.trim();
    let (mine, label) = if let Some(n) = id.strip_prefix("bind:") {
        let i: usize = n.parse().map_err(|_| format!("no row {id}"))?;
        let b = bindings.get(i).ok_or_else(|| format!("no row {id}"))?;
        (Some(i), super::actions::label_in(b, &layout_codes(store)))
    } else {
        let k: usize = id
            .strip_prefix("unbound:")
            .and_then(|n| n.parse().ok())
            .ok_or_else(|| format!("no row {id}"))?;
        let d = default_list(Kind::Metator, "bindings");
        let b = d.get(k).ok_or_else(|| format!("no row {id}"))?;
        (None, super::actions::label_in(b, &layout_codes(store)))
    };
    if t.is_empty() {
        let Some(i) = mine else {
            return Err(format!("{label} is not set already"));
        };
        let op = with_list(doc, "bindings", Op::RemoveEntry(p("bindings"), i));
        store
            .apply(Kind::Metator, &op, &format!("{label}: removed"))
            .map_err(|r| refused(Kind::Metator, r))?;
        return Ok(Row::note(Page::Shortcuts, "", format!("{label} removed")));
    }
    let chord: crate::Chord = t.parse().map_err(|e| format!("“{t}” is not a shortcut: {e}"))?;
    let chord = chord.to_string();
    let mut ops = Vec::new();
    if let Some(other) = chord_taken(doc, &chord, mine) {
        if !take {
            let who = super::actions::label_in(&bindings[other], &layout_codes(store));
            return Err(format!("conflict: {} is already “{who}”", keycaps(&chord)));
        }
        ops.push(Op::RemoveEntry(p("bindings"), other));
    }
    let ch = Value::String(chord.clone());
    match (mine, id.strip_prefix("unbound:").and_then(|k| k.parse::<usize>().ok())) {
        (Some(i), _) => ops.insert(0, Op::Set(p("bindings").index(i).join("chord"), ch)),
        (None, Some(k)) => {
            let d = default_list(Kind::Metator, "bindings")[k].clone();
            let mut entry = ordered(&d);
            entry[0].1 = ch;
            ops.insert(0, Op::Push(p("bindings"), entry, None));
        }
        _ => return Err(format!("no row {id}")),
    }
    let op = with_list(doc, "bindings", Op::Many(ops));
    store
        .apply(Kind::Metator, &op, &format!("{label}: {}", keycaps(&chord)))
        .map_err(|r| refused(Kind::Metator, r))?;
    // Its place in the list may have moved (an entry before it removed, or
    // a default bound again at the end): found again by its keys.
    let doc = store.doc(Kind::Metator);
    let at = chord_taken(doc, &chord, None).ok_or("the shortcut was not written")?;
    row(store, &format!("bind:{at}"), ctx).ok_or_else(|| "the shortcut was not written".into())
}

/// Every id the interface gives a row for, page by page, but notes and
/// `open` rows.
pub fn ids(store: &Store, ctx: &Context) -> Vec<String> {
    Page::ALL
        .into_iter()
        .flat_map(|p| rows(store, p, ctx))
        .filter(|r| !matches!(r.kind, "note" | "open"))
        .map(|r| r.id)
        .collect()
}

/// Every plain setting of the catalogue.
pub fn settings() -> &'static [Setting] {
    SETTINGS
}

/// A chord as keycaps for a person: `Super + Shift + Q`.
pub fn keycaps(chord: &str) -> String {
    chord
        .split('+')
        .map(|k| match k {
            "Return" => "Enter",
            "Page_Up" => "Page Up",
            "Page_Down" => "Page Down",
            "BackSpace" => "Backspace",
            "bracketleft" => "[",
            "bracketright" => "]",
            "comma" => ",",
            "period" => ".",
            "minus" => "−",
            "equal" => "=",
            "plus" => "+",
            "slash" => "/",
            "backslash" => "\\",
            "semicolon" => ";",
            "apostrophe" => "'",
            "grave" => "`",
            "Left" => "←",
            "Right" => "→",
            "Up" => "↑",
            "Down" => "↓",
            "MouseLeft" => "Left button",
            "MouseRight" => "Right button",
            "MouseMiddle" => "Middle button",
            "MouseBack" => "Back button",
            "MouseForward" => "Forward button",
            "XF86AudioRaiseVolume" => "Volume Up",
            "XF86AudioLowerVolume" => "Volume Down",
            "XF86AudioMute" => "Mute",
            "XF86AudioPlay" => "Play",
            "XF86AudioNext" => "Next",
            "XF86AudioPrev" => "Previous",
            "XF86AudioPause" => "Pause",
            "XF86AudioMicMute" => "Microphone Mute",
            "XF86MonBrightnessUp" => "Brightness Up",
            "XF86MonBrightnessDown" => "Brightness Down",
            other => other,
        })
        .collect::<Vec<_>>()
        .join(" + ")
}
