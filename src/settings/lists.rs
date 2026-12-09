//! The settings that are lists, as the interface gives them: lists of values
//! (`list` rows: the keyboard layouts, the layouts the arrangement key goes
//! round, the column widths, the bar's modules, the dock's programs, the
//! launcher's folders) and lists of tables (`records` rows: the window
//! rules; the shortcuts, each a page of its own). A look draws them as
//! VictiDE's Settings does: each value or entry on a line of its own, taken
//! out, moved, and added from what there is to choose from.
//!
//! * `rows ID:N` (`rules:2`, `bindings:7`): an entry's fields, each a row
//!   set as any other (`rules:2:app_id`);
//! * `rows ID:new {…}`: the fields of an entry not yet written, the values
//!   typed so far given as a TOML inline table of texts
//!   (`{ app_id = "foot", floating = "true" }`);
//! * `add ID VALUE` (a list) or `add ID {…}` (a record), `remove ID N`,
//!   `move ID FROM TO`.

use std::collections::BTreeMap;

use toml::Value;

use super::actions;
use super::catalog::{LAYOUTS, MODES, Page, TILING_LAYOUTS};
use super::edit::{KeyPath, Op};
use super::iface::{self, Choice, Context, Item, Row, file_of, keycaps, refused, show};
use super::records::{F, RULE_DO, RULE_MATCH, SNAPS, arg_fields, text_of, value_of};
use super::store::{Doc, Kind, Parsed, Store};
use super::xkb::{self, Registry};
use crate::BarModule;

/// One list of values.
struct ListDef {
    id: &'static str,
    page: Page,
    section: &'static str,
    label: &'static str,
    help: &'static str,
    kind: Kind,
    key: &'static str,
    ordered: bool,
    placeholder: &'static str,
}

const LISTS: &[ListDef] = &[
    ListDef {
        id: "layout_cycle",
        page: Page::Windows,
        section: "Arrangement",
        label: "Layouts the arrangement key goes round",
        help: "In tiling mode, in this order",
        kind: Kind::Metator,
        key: "layout.cycle",
        ordered: true,
        placeholder: "",
    },
    ListDef {
        id: "column_presets",
        page: Page::Windows,
        section: "Columns",
        label: "Column widths to step through",
        help: "Shares of the screen, 0.1 to 1, smallest first",
        kind: Kind::Metator,
        key: "columns.presets",
        ordered: true,
        placeholder: "0.5",
    },
    ListDef {
        id: "bar_left",
        page: Page::Bar,
        section: "Bar modules",
        label: "On the left",
        help: "What the bar shows on its left, in order",
        kind: Kind::Shell,
        key: "bar.modules_left",
        ordered: true,
        placeholder: "",
    },
    ListDef {
        id: "bar_center",
        page: Page::Bar,
        section: "Bar modules",
        label: "In the middle",
        help: "What the bar shows in its middle, in order",
        kind: Kind::Shell,
        key: "bar.modules_center",
        ordered: true,
        placeholder: "",
    },
    ListDef {
        id: "bar_right",
        page: Page::Bar,
        section: "Bar modules",
        label: "On the right",
        help: "What the bar shows on its right, in order",
        kind: Kind::Shell,
        key: "bar.modules_right",
        ordered: true,
        placeholder: "",
    },
    ListDef {
        id: "dock_pinned",
        page: Page::Bar,
        section: "Dock",
        label: "Kept in the dock",
        help: "Programs by their desktop entry's name, such as org.gnome.Nautilus",
        kind: Kind::Shell,
        key: "dock.pinned",
        ordered: true,
        placeholder: "firefox",
    },
    ListDef {
        id: "launcher_folders",
        page: Page::Bar,
        section: "Launcher",
        label: "Folders the launcher finds files in",
        help: "Searched with the apps; ~ is your home folder",
        kind: Kind::Shell,
        key: "launcher.files.folders",
        ordered: false,
        placeholder: "~/Documents",
    },
];

/// The lists of tables: the record page's id, its page, its file and key.
/// A list of records: its id, its page, the file and the key of the list.
type Record = (&'static str, Page, Kind, &'static str);

const RECORDS: &[Record] = &[
    ("rules", Page::Rules, Kind::Metator, "rules"),
    ("bindings", Page::Shortcuts, Kind::Metator, "bindings"),
];

/// The registry of keyboard layouts (read once: it does not change while a
/// program runs).
fn registry() -> &'static Registry {
    static R: std::sync::OnceLock<Registry> = std::sync::OnceLock::new();
    R.get_or_init(|| {
        let path = std::env::var_os("VICTI_XKB_RULES").map_or_else(|| xkb::RULES.into(), std::path::PathBuf::from);
        Registry::load(&path)
    })
}

fn choices(list: &[(&str, &str)]) -> Vec<Choice> {
    list.iter()
        .map(|(v, l)| Choice {
            value: (*v).to_owned(),
            label: (*l).to_owned(),
        })
        .collect()
}

fn value_list(doc: &Doc, key: &str) -> Vec<Value> {
    doc.value_at(&KeyPath::parse(key))
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
}

// ── the rows ────────────────────────────────────────────────────────────

/// The list rows of a page, by section, where the page puts them.
pub fn rows(store: &Store, page: Page) -> Vec<Row> {
    let mut out = Vec::new();
    if page == Page::Keyboard {
        out.push(layouts_row(store));
        out.push(switch_row(store));
    }
    for d in LISTS.iter().filter(|d| d.page == page) {
        out.push(list_row(store, d));
    }
    if page == Page::Rules {
        out.push(rules_row(store));
    }
    if page == Page::Shortcuts {
        out.insert(0, new_shortcut_row());
    }
    out
}

fn disabled_if_broken(mut r: Row, doc: &Doc) -> Row {
    if let Some(e) = &doc.error {
        r.enabled = false;
        r.why = format!("{} has an error: {}", doc.kind.file_name(), e.message);
    }
    r
}

fn layouts_row(store: &Store) -> Row {
    let doc = store.doc(Kind::Limen);
    let (layout, variant) = match &doc.value {
        Parsed::Limen(l) => (l.input.keyboard.layout.clone(), l.input.keyboard.variant.clone()),
        _ => (String::new(), String::new()),
    };
    let reg = registry();
    let mut r = Row::new("kb_layouts", Page::Keyboard, "Layouts", "list", "Keyboard layouts");
    r.help = "The first is the one a session starts with; the switch key goes round them in this order".into();
    r.file = file_of(Kind::Limen);
    r.key = "input.keyboard.layout".into();
    r.ordered = true;
    r.items = xkb::pairs(&layout, &variant)
        .into_iter()
        .map(|(l, v)| Item {
            value: Value::String(if v.is_empty() { l.clone() } else { format!("{l}:{v}") }),
            label: reg.layout_name(&l),
            help: if v.is_empty() {
                l.clone()
            } else {
                format!("{l}, {}", reg.variant_name(&l, &v))
            },
        })
        .collect();
    r.value = Some(Value::Array(r.items.iter().map(|i| i.value.clone()).collect()));
    r.add = reg
        .layouts
        .iter()
        .map(|(n, d)| Choice {
            value: n.clone(),
            label: d.clone(),
        })
        .collect();
    r.placeholder = "us, or de:nodeadkeys".into();
    disabled_if_broken(r, doc)
}

/// The keys that switch layouts (xkb's `grp:` options).
fn switch_row(store: &Store) -> Row {
    let doc = store.doc(Kind::Limen);
    let options = match &doc.value {
        Parsed::Limen(l) => l.input.keyboard.options.clone(),
        _ => String::new(),
    };
    let reg = registry();
    let mut r = Row::new("kb_switch", Page::Keyboard, "Layouts", "choice", "Switch layouts with");
    r.help = "Keys that go to the next layout; a shortcut can switch them too".into();
    r.file = file_of(Kind::Limen);
    r.key = "input.keyboard.options".into();
    r.choices.push(Choice {
        value: String::new(),
        label: "No key".into(),
    });
    let mut grp: Vec<(String, String)> = reg.options.get("grp").cloned().unwrap_or_default();
    if grp.is_empty() {
        grp = [
            ("grp:alt_shift_toggle", "Alt+Shift"),
            ("grp:ctrl_shift_toggle", "Ctrl+Shift"),
            ("grp:win_space_toggle", "Win+Space"),
            ("grp:caps_toggle", "Caps Lock"),
        ]
        .iter()
        .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
        .collect();
    }
    let now = xkb::option_of(&options, "grp").unwrap_or_default();
    if !now.is_empty() && !grp.iter().any(|(n, _)| *n == now) {
        grp.push((now.clone(), now.clone()));
    }
    r.choices
        .extend(grp.into_iter().map(|(value, label)| Choice { value, label }));
    r.add = r.choices.clone();
    r.value = Some(Value::String(now.clone()));
    r.shown = r
        .choices
        .iter()
        .find(|c| c.value == now)
        .map_or(now, |c| c.label.clone());
    r.default = Some(Value::String(String::new()));
    r.modified = r.value != r.default;
    disabled_if_broken(r, doc)
}

fn list_row(store: &Store, d: &ListDef) -> Row {
    let doc = store.doc(d.kind);
    let mut r = Row::new(d.id, d.page, d.section, "list", d.label);
    r.help = d.help.into();
    r.file = file_of(d.kind);
    r.key = d.key.into();
    r.ordered = d.ordered;
    r.placeholder = d.placeholder.into();
    let values = value_list(doc, d.key);
    let named = |v: &Value| -> String {
        let s = show(v);
        match d.id {
            "layout_cycle" => LAYOUTS
                .iter()
                .find(|(k, _)| *k == s)
                .map_or(s, |(_, l)| (*l).to_owned()),
            "column_presets" => format!("{} %", (v.as_float().unwrap_or(0.0) * 100.0).round()),
            _ => s,
        }
    };
    r.items = values
        .iter()
        .map(|v| Item {
            value: v.clone(),
            label: named(v),
            help: String::new(),
        })
        .collect();
    r.value = Some(Value::Array(values));
    r.default = doc.default_at(&KeyPath::parse(d.key));
    r.modified = doc.sets(&KeyPath::parse(d.key)) && r.value != r.default;
    r.add = match d.id {
        "layout_cycle" => choices(TILING_LAYOUTS),
        "bar_left" | "bar_center" | "bar_right" => BarModule::ALL
            .iter()
            .map(|m| Choice {
                value: m.name().to_owned(),
                label: m.name().replace('_', " "),
            })
            .collect(),
        _ => Vec::new(),
    };
    disabled_if_broken(r, doc)
}

/// A rule's matchers, as its line says them.
fn rule_label(t: &Value) -> String {
    let m: Vec<String> = RULE_MATCH
        .iter()
        .filter_map(|(k, l, _, _)| t.get(*k).map(|v| format!("{l} {}", show(v))))
        .collect();
    if m.is_empty() {
        "Every window".into()
    } else {
        m.join(", ")
    }
}

/// What a rule does, as the line under it says it.
fn rule_help(t: &Value) -> String {
    let d: Vec<String> = RULE_DO
        .iter()
        .filter_map(|(k, l, f, _)| t.get(*k).map(|v| format!("{l}: {}", field_text(*f, v))))
        .collect();
    if d.is_empty() {
        "Does nothing yet".into()
    } else {
        d.join("; ")
    }
}

fn field_text(f: F, v: &Value) -> String {
    match (f, v) {
        (F::Tri, Value::Boolean(b)) => if *b { "yes" } else { "no" }.into(),
        _ => text_of(f, v),
    }
}

fn rules_row(store: &Store) -> Row {
    let doc = store.doc(Kind::Metator);
    let list = iface::list(doc, "rules");
    let mut r = Row::new("rules", Page::Rules, "Rules", "records", "Window rules");
    r.help = "Each applies to a window that opens and matches it; a later one wins over an earlier one".into();
    r.file = file_of(Kind::Metator);
    r.key = "rules".into();
    r.ordered = true;
    r.record = "rules".into();
    r.items = list
        .iter()
        .map(|t| Item {
            value: t.clone(),
            label: rule_label(t),
            help: rule_help(t),
        })
        .collect();
    r.value = Some(Value::Array(list));
    disabled_if_broken(r, doc)
}

fn new_shortcut_row() -> Row {
    let mut r = Row::new("bindings", Page::Shortcuts, "", "records", "Add a shortcut");
    r.help = "A command of your own, or any action of the window manager, on keys you choose".into();
    r.file = file_of(Kind::Metator);
    r.key = "bindings".into();
    r.record = "bindings".into();
    r
}

// ── an entry's page ─────────────────────────────────────────────────────

/// Which record page `id` names: (list, entry or none for a new one).
fn record_of(id: &str) -> Option<(&'static Record, Option<usize>)> {
    let (name, n) = id.split_once(':')?;
    let def = RECORDS.iter().find(|r| r.0 == name)?;
    match n {
        "new" => Some((def, None)),
        n => n.parse().ok().map(|i| (def, Some(i))),
    }
}

/// Whether `id` names an entry's page (`rules:2`, `bindings:new`).
pub fn is_record(id: &str) -> bool {
    record_of(id.split_whitespace().next().unwrap_or("")).is_some()
}

/// A draft's texts, from the TOML inline table a look sends
/// (`{ app_id = "foot" }`), by field.
pub fn draft(text: &str) -> Result<BTreeMap<String, String>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(BTreeMap::new());
    }
    let t: toml::Table = format!("d = {text}")
        .parse()
        .map_err(|e: toml::de::Error| format!("not a table of texts ({{ key = \"text\" }}): {}", e.message()))?;
    let d = t.get("d").and_then(Value::as_table).ok_or("not a table of texts")?;
    Ok(d.iter()
        .map(|(k, v)| (k.clone(), v.as_str().map_or_else(|| show(v), str::to_owned)))
        .collect())
}

/// The fields of an entry (`rules:2`), or of a new one with what is typed
/// so far (`rules:new`, `draft`), each a row.
pub fn record_rows(
    store: &Store,
    id: &str,
    draft: &BTreeMap<String, String>,
    ctx: &Context,
) -> Result<Vec<Row>, String> {
    let (def, at) = record_of(id).ok_or_else(|| format!("no page {id}"))?;
    let doc = store.doc(def.2);
    let entry: Option<Value> = match at {
        Some(i) => Some(
            iface::list(doc, def.3)
                .get(i)
                .cloned()
                .ok_or_else(|| format!("{} has no entry {}", def.3, i + 1))?,
        ),
        None => None,
    };
    let text = |key: &str, f: F| -> String {
        match &entry {
            Some(e) => e.get(key).map(|v| text_of(f, v)).unwrap_or_default(),
            None => draft.get(key).cloned().unwrap_or_default(),
        }
    };
    let base = match at {
        Some(i) => format!("{}:{i}", def.0),
        None => format!("{}:new", def.0),
    };
    let mut out = Vec::new();
    match def.0 {
        "rules" => {
            for (key, label, f, help) in RULE_MATCH.iter().chain(RULE_DO) {
                out.push(field_row(&base, def.1, key, label, *f, help, &text(key, *f)));
            }
        }
        _ => {
            // A shortcut: its keys, what it does, and what that acts on.
            let action = match &entry {
                Some(e) => e.get("action").and_then(Value::as_str).unwrap_or("").to_owned(),
                None => draft.get("action").cloned().unwrap_or_else(|| "spawn".into()),
            };
            let mut keys = match at {
                Some(i) => iface::row(store, &format!("bind:{i}"), ctx).ok_or_else(|| format!("no row bind:{i}"))?,
                None => {
                    let chord = draft.get("chord").cloned().unwrap_or_default();
                    let mut r = Row::new(format!("{base}:chord"), def.1, "Shortcut", "binding", "Keys");
                    r.shown = if chord.is_empty() {
                        "Not set".into()
                    } else {
                        keycaps(&chord)
                    };
                    r.value = Some(Value::String(chord));
                    r
                }
            };
            keys.section = "Shortcut".into();
            keys.label = "Keys".into();
            keys.help = "Pressed together".into();
            out.push(keys);
            let mut a = Row::new(format!("{base}:action"), def.1, "Shortcut", "choice", "What it does");
            a.choices = actions::ACTIONS
                .iter()
                .filter(|(n, _, _)| *n != "switch-layout")
                .map(|(n, l, _)| Choice {
                    value: (*n).to_owned(),
                    label: if *n == "spawn" {
                        "Run a command".into()
                    } else {
                        (*l).to_owned()
                    },
                })
                .collect();
            a.add = a.choices.clone();
            a.shown = a
                .choices
                .iter()
                .find(|c| c.value == action)
                .map_or_else(|| action.clone(), |c| c.label.clone());
            a.value = Some(Value::String(action.clone()));
            a.help = "Grouped as the Shortcuts page groups them".into();
            out.push(a);
            if action == "spawn" {
                let cmd = match &entry {
                    Some(e) => e
                        .get("command")
                        .and_then(Value::as_array)
                        .map(|a| {
                            let w: Vec<String> = a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect();
                            super::words::join_words(&w)
                        })
                        .unwrap_or_default(),
                    None => draft.get("command").cloned().unwrap_or_default(),
                };
                let mut c = Row::new(format!("{base}:command"), def.1, "Shortcut", "words", "Command");
                c.help = "As typed in a terminal".into();
                c.placeholder = "foot -e htop".into();
                c.shown = if cmd.is_empty() { "Not set".into() } else { cmd.clone() };
                c.value = (!cmd.is_empty()).then_some(Value::String(cmd));
                out.push(c);
            }
            for (key, label, f, help) in arg_fields(&action) {
                out.push(field_row(&base, def.1, key, label, *f, help, &text(key, *f)));
            }
        }
    }
    for r in &mut out {
        r.file = file_of(def.2);
        r.record = base.clone();
        if let Some(e) = &doc.error {
            r.enabled = false;
            r.why = format!("{} has an error: {}", def.2.file_name(), e.message);
        }
    }
    Ok(out)
}

/// One field of an entry as a row: a choice for yes/no/leave and the lists
/// of names, a typed text for the rest.
fn field_row(base: &str, page: Page, key: &str, label: &str, f: F, help: &str, text: &str) -> Row {
    let id = format!("{base}:{key}");
    let leave = Choice {
        value: String::new(),
        label: "Leave".into(),
    };
    let named =
        |list: &[(&str, &str)]| -> Vec<Choice> { std::iter::once(leave.clone()).chain(choices(list)).collect() };
    let (kind, list) = match f {
        F::Tri => (
            "choice",
            vec![
                leave.clone(),
                Choice {
                    value: "true".into(),
                    label: "Yes".into(),
                },
                Choice {
                    value: "false".into(),
                    label: "No".into(),
                },
            ],
        ),
        F::Frame => ("choice", choices(&[("true", "Frame"), ("false", "No frame")])),
        F::Layout => ("choice", named(TILING_LAYOUTS)),
        F::Snap => ("choice", named(SNAPS)),
        F::Mode => (
            "choice",
            MODES
                .iter()
                .map(|(v, l, _)| Choice {
                    value: (*v).to_owned(),
                    label: (*l).to_owned(),
                })
                .collect(),
        ),
        _ => ("text", Vec::new()),
    };
    let section = if RULE_MATCH.iter().any(|m| m.0 == key) && base.starts_with("rules") {
        "Matches"
    } else if base.starts_with("rules") {
        "Does"
    } else {
        "Shortcut"
    };
    let mut r = Row::new(id, page, section, kind, label);
    r.help = help.to_owned();
    r.value = (!text.is_empty()).then(|| Value::String(text.to_owned()));
    r.shown = if kind == "choice" {
        list.iter()
            .find(|c| c.value == text)
            .map_or_else(|| text.to_owned(), |c| c.label.clone())
    } else if text.is_empty() {
        if base.starts_with("rules") && RULE_MATCH.iter().any(|m| m.0 == key) {
            "Any".into()
        } else {
            "Leave".into()
        }
    } else {
        text.to_owned()
    };
    r.placeholder = super::records::example(key, f).into();
    r.choices = list;
    r
}

// ── changing them ───────────────────────────────────────────────────────

/// Sets a field of an entry (`rules:2:floating`), the switch key
/// (`kb_switch`); `None` when `id` is none of these.
pub fn set(store: &mut Store, id: &str, text: &str) -> Option<Result<(), String>> {
    if id == "kb_switch" {
        return Some(set_switch(store, text));
    }
    let mut parts = id.splitn(3, ':');
    let (name, n, key) = (parts.next()?, parts.next()?, parts.next()?);
    let def = RECORDS.iter().find(|r| r.0 == name)?;
    let i: usize = n.parse().ok()?;
    Some(set_field(store, def, i, key, text))
}

/// Puts a list back to its default (its key leaves the file), the switch
/// key to none; `None` when `id` is none of these.
pub fn reset(store: &mut Store, id: &str) -> Option<Result<(), String>> {
    if id == "kb_switch" {
        return Some(set_switch(store, ""));
    }
    let (kind, keys, label): (Kind, Vec<&str>, &str) = if id == "kb_layouts" {
        (
            Kind::Limen,
            vec!["input.keyboard.layout", "input.keyboard.variant"],
            "Keyboard layouts",
        )
    } else {
        let d = LISTS.iter().find(|d| d.id == id)?;
        (d.kind, vec![d.key], d.label)
    };
    store.doc_mut(kind).reload();
    let op = Op::Many(keys.into_iter().map(|k| Op::Remove(KeyPath::parse(k))).collect());
    Some(
        store
            .apply(kind, &op, &format!("{label}: default"))
            .map(|_| ())
            .map_err(|r| refused(kind, r)),
    )
}

fn set_switch(store: &mut Store, text: &str) -> Result<(), String> {
    store.doc_mut(Kind::Limen).reload();
    let doc = store.doc(Kind::Limen);
    let options = match &doc.value {
        Parsed::Limen(l) => l.input.keyboard.options.clone(),
        _ => String::new(),
    };
    let t = text.trim();
    let with = (!t.is_empty()).then_some(t);
    if with.is_some_and(|w| !w.starts_with("grp:")) {
        return Err(format!("“{t}” is not a key that switches layouts (grp:…)"));
    }
    let new = xkb::replace_group(&options, "grp", with);
    let op = if new.is_empty() {
        Op::Remove(KeyPath::parse("input.keyboard.options"))
    } else {
        Op::Set(KeyPath::parse("input.keyboard.options"), Value::String(new))
    };
    store
        .apply(Kind::Limen, &op, "Switch layouts with")
        .map(|_| ())
        .map_err(|r| refused(Kind::Limen, r))
}

/// What a shortcut's argument is when its action is changed to one that
/// needs it: something it can be written with, changed next on its page.
fn first_arg(action: &str) -> Vec<(String, Value)> {
    let v = |k: &str, v: Value| vec![(k.to_owned(), v)];
    match action {
        "spawn" => v(
            "command",
            Value::Array(vec![
                Value::String("victi-shell".into()),
                Value::String("terminal".into()),
            ]),
        ),
        "focus-workspace" | "move-window-to-workspace" | "move-column-to-workspace" | "move-workspace-to-index" => {
            v("workspace", Value::Integer(1))
        }
        "focus-column" | "move-column-to-index" => v("column", Value::Integer(1)),
        "focus-output" | "move-window-to-output" | "move-column-to-output" | "move-workspace-to-output" => {
            v("output", Value::String("DP-1".into()))
        }
        "set-column-width" => v("width", Value::String("50%".into())),
        "set-window-height" => v("height", Value::String("50%".into())),
        "set-layout" => v("layout", Value::String("master-stack".into())),
        "set-mode" => v("mode", Value::String("scrolling".into())),
        _ => Vec::new(),
    }
}

/// The keys of a binding that name what its action acts on.
const ARG_KEYS: &[&str] = &[
    "command",
    "workspace",
    "column",
    "output",
    "width",
    "height",
    "layout",
    "mode",
    "keyboard_layout",
];

fn set_field(store: &mut Store, def: &Record, i: usize, key: &str, text: &str) -> Result<(), String> {
    store.doc_mut(def.2).reload();
    let doc = store.doc(def.2);
    let list = iface::list(doc, def.3);
    let entry = list.get(i).ok_or_else(|| format!("{} has no entry {}", def.3, i + 1))?;
    let at = KeyPath::parse(def.3).index(i);
    let t = text.trim();
    let (ops, what) = if def.0 == "bindings" && key == "action" {
        let action = t;
        if !actions::known(action) {
            return Err(format!("“{action}” is not an action"));
        }
        let mut ops = vec![Op::Set(at.join("action"), Value::String(action.to_owned()))];
        let keep: Vec<&str> = match action {
            "spawn" => vec!["command"],
            a => arg_fields(a).iter().map(|f| f.0).collect(),
        };
        for k in ARG_KEYS.iter().filter(|k| !keep.contains(k)) {
            if entry.get(*k).is_some() {
                ops.push(Op::Remove(at.join(k)));
            }
        }
        for (k, v) in first_arg(action) {
            if entry.get(&k).is_none() {
                ops.push(Op::Set(at.join(&k), v));
            }
        }
        (ops, format!("Shortcut: {action}"))
    } else if def.0 == "bindings" && key == "command" {
        let w = super::words::words(t);
        if w.is_empty() {
            return Err("a command is needed".into());
        }
        (
            vec![Op::Set(
                at.join("command"),
                Value::Array(w.into_iter().map(Value::String).collect()),
            )],
            "Shortcut: command".into(),
        )
    } else {
        let action = entry.get("action").and_then(Value::as_str).unwrap_or("");
        let f = RULE_MATCH
            .iter()
            .chain(RULE_DO)
            .chain(arg_fields(action))
            .find(|f| f.0 == key)
            .map(|f| f.2)
            .ok_or_else(|| format!("no field {key}"))?;
        let t = match (f, t.to_ascii_lowercase().as_str()) {
            (F::Tri, "leave") => "",
            (F::Tri, "yes" | "on") => "true",
            (F::Tri, "no" | "off") => "false",
            _ => t,
        };
        match value_of(f, t)? {
            Some(v) => (vec![Op::Set(at.join(key), v)], format!("{}: {key}", def.0)),
            None => (vec![Op::Remove(at.join(key))], format!("{}: {key} left", def.0)),
        }
    };
    let op = if def.0 == "bindings" {
        iface::with_list(doc, "bindings", Op::Many(ops))
    } else {
        Op::Many(ops)
    };
    store
        .apply(def.2, &op, &what)
        .map(|_| ())
        .map_err(|r| refused(def.2, r))
}

/// The keyboard layouts as written: `layout` and `variant` together. The
/// default layout alone is not written: its key leaves the file, as a
/// list that is the default one again does.
pub fn layouts_op(pairs: &[(String, String)]) -> Op {
    let (layout, variant) = xkb::unpair(pairs);
    let key = KeyPath::parse("input.keyboard.layout");
    let default = super::store::lookup(&super::store::defaults(Kind::Limen).to_value(), &key).cloned();
    let mut ops = vec![
        if variant.is_empty() && default == Some(Value::String(layout.clone())) {
            Op::Remove(key)
        } else {
            Op::Set(key, Value::String(layout))
        },
    ];
    ops.push(if variant.is_empty() {
        Op::Remove(KeyPath::parse("input.keyboard.variant"))
    } else {
        Op::Set(KeyPath::parse("input.keyboard.variant"), Value::String(variant))
    });
    Op::Many(ops)
}

fn layout_pairs(store: &Store) -> Vec<(String, String)> {
    match &store.doc(Kind::Limen).value {
        Parsed::Limen(l) => xkb::pairs(&l.input.keyboard.layout, &l.input.keyboard.variant),
        _ => Vec::new(),
    }
}

/// `add ID VALUE`: a value at the end of a list, or an entry made from a
/// JSON object of its fields' texts at the end of a list of tables.
pub fn add(store: &mut Store, id: &str, text: &str) -> Result<(), String> {
    let t = text.trim();
    if id == "kb_layouts" {
        store.doc_mut(Kind::Limen).reload();
        let (l, v) = t
            .split_once([':', '('])
            .map_or((t.to_owned(), String::new()), |(l, v)| {
                (l.trim().to_owned(), v.trim_end_matches(')').trim().to_owned())
            });
        if l.is_empty() || !l.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            return Err(format!("“{t}” is not a layout's name (such as us, or de:nodeadkeys)"));
        }
        let reg = registry();
        if !reg.layouts.is_empty() && !reg.layouts.iter().any(|(n, _)| *n == l) {
            return Err(format!("there is no layout “{l}”"));
        }
        let mut pairs = layout_pairs(store);
        if pairs.iter().any(|p| p.0 == l && p.1 == v) {
            return Err(format!("{} is there already", reg.layout_name(&l)));
        }
        pairs.push((l.clone(), v));
        return store
            .apply(
                Kind::Limen,
                &layouts_op(&pairs),
                &format!("Keyboard layouts: {l} added"),
            )
            .map(|_| ())
            .map_err(|r| refused(Kind::Limen, r));
    }
    if let Some(def) = RECORDS.iter().find(|r| r.0 == id) {
        return add_record(store, def, t);
    }
    let d = LISTS
        .iter()
        .find(|d| d.id == id)
        .ok_or_else(|| format!("no list {id}"))?;
    if t.is_empty() {
        return Err("nothing to add".into());
    }
    store.doc_mut(d.kind).reload();
    let v = match d.id {
        "column_presets" => {
            let f: f64 = t
                .trim_end_matches('%')
                .trim()
                .replace(',', ".")
                .parse()
                .map_err(|_| format!("“{t}” is not a number"))?;
            Value::Float(if t.ends_with('%') || f > 1.0 { f / 100.0 } else { f })
        }
        _ => Value::String(t.to_owned()),
    };
    let doc = store.doc(d.kind);
    if value_list(doc, d.key).contains(&v) {
        return Err(format!("{} is there already", show(&v)));
    }
    let op = if d.id == "column_presets" {
        // Kept smallest first, as metator steps through them.
        let mut all = value_list(doc, d.key);
        all.push(v.clone());
        all.sort_by(|a, b| a.as_float().unwrap_or(0.0).total_cmp(&b.as_float().unwrap_or(0.0)));
        Op::Set(KeyPath::parse(d.key), Value::Array(all))
    } else if d.id.starts_with("bar_") {
        // A module is on one side of the bar: added here, it leaves the
        // side it was on (each side then written, as victi-config wants a
        // side that loses one written).
        let mut ops = Vec::new();
        for other in LISTS.iter().filter(|o| o.id.starts_with("bar_") && o.id != d.id) {
            let mut l = value_list(doc, other.key);
            if l.contains(&v) {
                l.retain(|x| *x != v);
                ops.push(Op::Set(KeyPath::parse(other.key), Value::Array(l)));
            }
        }
        let mut mine = value_list(doc, d.key);
        mine.push(v.clone());
        ops.push(Op::Set(KeyPath::parse(d.key), Value::Array(mine)));
        Op::Many(ops)
    } else {
        Op::Append(KeyPath::parse(d.key), v.clone())
    };
    store
        .apply(d.kind, &op, &format!("{}: {} added", d.label, show(&v)))
        .map(|_| ())
        .map_err(|r| refused(d.kind, r))
}

fn add_record(store: &mut Store, def: &Record, json: &str) -> Result<(), String> {
    let fields = draft(json)?;
    store.doc_mut(def.2).reload();
    let mut entry: Vec<(String, Value)> = Vec::new();
    let what = if def.0 == "bindings" {
        let chord_text = fields.get("chord").map(|c| c.trim()).unwrap_or("");
        if chord_text.is_empty() {
            return Err("keys are needed".into());
        }
        let chord: crate::Chord = chord_text
            .parse()
            .map_err(|e| format!("“{chord_text}” is not a shortcut: {e}"))?;
        let chord = chord.to_string();
        if let Some(other) = iface::chord_taken(store.doc(def.2), &chord, None) {
            let b = &iface::list(store.doc(def.2), "bindings")[other];
            return Err(format!(
                "conflict: {} is already “{}”",
                keycaps(&chord),
                actions::label_in(b, &iface::layout_codes(store))
            ));
        }
        let action = fields.get("action").map_or("spawn", String::as_str);
        if !actions::known(action) {
            return Err(format!("“{action}” is not an action"));
        }
        entry.push(("chord".into(), Value::String(chord.clone())));
        entry.push(("action".into(), Value::String(action.to_owned())));
        if action == "spawn" {
            let w = super::words::words(fields.get("command").map_or("", String::as_str));
            if w.is_empty() {
                return Err("a command is needed".into());
            }
            entry.push((
                "command".into(),
                Value::Array(w.into_iter().map(Value::String).collect()),
            ));
        }
        for (k, _, f, _) in arg_fields(action) {
            if let Some(v) = value_of(*f, fields.get(*k).map_or("", String::as_str))? {
                entry.push(((*k).to_owned(), v));
            }
        }
        format!("Shortcut {}: added", keycaps(&chord))
    } else {
        for (k, _, f, _) in RULE_MATCH.iter().chain(RULE_DO) {
            let t = fields.get(*k).map_or("", String::as_str);
            let t = match (f, t.to_ascii_lowercase().as_str()) {
                (F::Tri, "leave") => "",
                (F::Tri, "yes" | "on") => "true",
                (F::Tri, "no" | "off") => "false",
                _ => t,
            };
            if let Some(v) = value_of(*f, t)? {
                entry.push(((*k).to_owned(), v));
            }
        }
        if !RULE_MATCH.iter().any(|(k, _, _, _)| entry.iter().any(|(e, _)| e == k)) {
            return Err("a rule needs an app id or a title to match (* for every window)".into());
        }
        "Window rule: added".to_owned()
    };
    let doc = store.doc(def.2);
    let push = Op::Push(KeyPath::parse(def.3), entry, None);
    let op = if def.0 == "bindings" {
        iface::with_list(doc, "bindings", push)
    } else {
        push
    };
    store
        .apply(def.2, &op, &what)
        .map(|_| ())
        .map_err(|r| refused(def.2, r))
}

/// `remove ID N`: the value or entry `N` (from 0) taken out.
pub fn remove(store: &mut Store, id: &str, n: usize) -> Result<(), String> {
    if id == "kb_layouts" {
        store.doc_mut(Kind::Limen).reload();
        let mut pairs = layout_pairs(store);
        if n >= pairs.len() {
            return Err(format!("there is no layout {}", n + 1));
        }
        if pairs.len() == 1 {
            return Err("the last layout stays: a keyboard needs one".into());
        }
        let (l, _) = pairs.remove(n);
        return store
            .apply(
                Kind::Limen,
                &layouts_op(&pairs),
                &format!("Keyboard layouts: {l} taken out"),
            )
            .map(|_| ())
            .map_err(|r| refused(Kind::Limen, r));
    }
    if let Some(def) = RECORDS.iter().find(|r| r.0 == id) {
        store.doc_mut(def.2).reload();
        let doc = store.doc(def.2);
        if n >= iface::list(doc, def.3).len() {
            return Err(format!("{} has no entry {}", def.3, n + 1));
        }
        let op = Op::RemoveEntry(KeyPath::parse(def.3), n);
        let op = if def.0 == "bindings" {
            iface::with_list(doc, "bindings", op)
        } else {
            op
        };
        return store
            .apply(def.2, &op, &format!("{}: entry {} taken out", def.3, n + 1))
            .map(|_| ())
            .map_err(|r| refused(def.2, r));
    }
    let d = LISTS
        .iter()
        .find(|d| d.id == id)
        .ok_or_else(|| format!("no list {id}"))?;
    store.doc_mut(d.kind).reload();
    let len = value_list(store.doc(d.kind), d.key).len();
    if n >= len {
        return Err(format!("{} has {len}, not {}", d.label, n + 1));
    }
    store
        .apply(
            d.kind,
            &Op::RemoveItem(KeyPath::parse(d.key), n),
            &format!("{}: one taken out", d.label),
        )
        .map(|_| ())
        .map_err(|r| refused(d.kind, r))
}

/// `move ID FROM TO`: a value or entry moved to another place.
pub fn move_to(store: &mut Store, id: &str, from: usize, to: usize) -> Result<(), String> {
    if id == "kb_layouts" {
        store.doc_mut(Kind::Limen).reload();
        let mut pairs = layout_pairs(store);
        if from >= pairs.len() || to >= pairs.len() {
            return Err(format!("there are {} layouts", pairs.len()));
        }
        let p = pairs.remove(from);
        pairs.insert(to, p);
        return store
            .apply(Kind::Limen, &layouts_op(&pairs), "Keyboard layouts: moved")
            .map(|_| ())
            .map_err(|r| refused(Kind::Limen, r));
    }
    if let Some(def) = RECORDS.iter().find(|r| r.0 == id) {
        store.doc_mut(def.2).reload();
        let doc = store.doc(def.2);
        let op = Op::MoveEntry(KeyPath::parse(def.3), from, to);
        let op = if def.0 == "bindings" {
            iface::with_list(doc, "bindings", op)
        } else {
            op
        };
        return store
            .apply(def.2, &op, &format!("{}: moved", def.3))
            .map(|_| ())
            .map_err(|r| refused(def.2, r));
    }
    let d = LISTS
        .iter()
        .find(|d| d.id == id)
        .ok_or_else(|| format!("no list {id}"))?;
    if !d.ordered {
        return Err(format!("{}: the order means nothing", d.label));
    }
    store.doc_mut(d.kind).reload();
    store
        .apply(
            d.kind,
            &Op::MoveItem(KeyPath::parse(d.key), from, to),
            &format!("{}: moved", d.label),
        )
        .map(|_| ())
        .map_err(|r| refused(d.kind, r))
}
