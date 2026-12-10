//! Options a plugin declares for itself, as rows of the settings interface
//! (victi-session's docs/plugins.md, §8).
//!
//! **One mechanism for plugins and looks.** A schema is `[options.KEY]`
//! tables in a manifest ([`Schema`]); its values live in `victi.toml` under
//! a place named by what declares them, a plugin or a look ([`Owner`]); [`rows`] gives them as
//! [`crate::settings::iface::Row`]s (the kinds and fields of VictiDE's own
//! settings, so `victi-shell msg settings`, VictiDE's Settings window and a
//! look that shows VictiDE's settings draw them with no new code), and
//! [`set`] / [`reset`] check a value against the schema and write it as
//! every setting is written (comments kept, the key taken out when it is
//! the default again).
//!
//! What a look adopts to give itself options the same way:
//!
//! 1. an `options: options::Schema` field in its manifest
//!    (`#[serde(default)] pub options: Schema`) and [`validate`] in its
//!    manifest check;
//! 2. [`Owner::Look`] for its place (`[look.options.ID]` of victi.toml, rows
//!    `look:ID:KEY` on the Appearance page): `LookConfig` gains
//!    `options: BTreeMap<String, toml::Table>`;
//! 3. the program that applies it reads [`values`] for the look's id and
//!    hands them to its scenes (as plugins get them in `victi.options`).

use std::collections::BTreeMap;

use serde::Deserialize;
use toml::Value;

use crate::settings::edit::{KeyPath, Op, Seg};
use crate::settings::iface::{Choice, Item, Row};
use crate::settings::store::{Kind as FileKind, Store};

/// At most this many options in a schema.
pub const MAX_OPTIONS: usize = 32;
/// The longest text an option takes.
pub const MAX_TEXT: usize = 1024;
/// The most lines a `list` option holds.
pub const MAX_LIST: usize = 64;

/// What an option is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OptionKind {
    Toggle,
    Number,
    Slider,
    Choice,
    Text,
    List,
}

impl OptionKind {
    /// The kind of the settings interface's row.
    pub fn row_kind(self) -> &'static str {
        match self {
            OptionKind::Toggle => "toggle",
            OptionKind::Number => "number",
            OptionKind::Slider => "slider",
            OptionKind::Choice => "choice",
            OptionKind::Text => "text",
            OptionKind::List => "list",
        }
    }
}

/// One of a `choice`'s values.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChoiceSpec {
    pub value: String,
    pub label: String,
}

/// `[options.KEY]`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptionSpec {
    pub kind: OptionKind,
    pub label: String,
    #[serde(default)]
    pub help: String,
    pub default: Value,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub choices: Vec<ChoiceSpec>,
    #[serde(default)]
    pub placeholder: String,
    pub max_len: Option<usize>,
}

/// The options of a manifest, by key.
pub type Schema = BTreeMap<String, OptionSpec>;

/// Whether `key` is an option's name: lower-case letters, digits and `_`,
/// starting with a letter, at most 40 bytes.
pub fn valid_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 40
        && key.starts_with(|c: char| c.is_ascii_lowercase())
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// Checks a schema: names, kinds' fields, defaults that fit.
pub fn validate(schema: &Schema) -> Result<(), String> {
    if schema.len() > MAX_OPTIONS {
        return Err(format!("options: at most {MAX_OPTIONS}"));
    }
    for (key, spec) in schema {
        let at = |m: String| format!("options.{key}: {m}");
        if !valid_key(key) {
            return Err(at(
                "a name of lower-case letters, digits and '_', starting with a letter".into(),
            ));
        }
        if spec.label.trim().is_empty() || spec.label.chars().count() > 80 || spec.label.chars().any(char::is_control) {
            return Err(at("label: 1 to 80 characters".into()));
        }
        if spec.help.len() > 400 {
            return Err(at("help: at most 400 bytes".into()));
        }
        let numeric = matches!(spec.kind, OptionKind::Number | OptionKind::Slider);
        if !numeric && (spec.min.is_some() || spec.max.is_some() || spec.step.is_some() || !spec.unit.is_empty()) {
            return Err(at("min, max, step and unit are for number and slider options".into()));
        }
        if numeric {
            let (Some(min), Some(max)) = (spec.min, spec.max) else {
                return Err(at("a number or slider option has min and max".into()));
            };
            if !(min.is_finite() && max.is_finite() && min < max) {
                return Err(at("min must be less than max".into()));
            }
            if let Some(step) = spec.step
                && !(step.is_finite() && step > 0.0)
            {
                return Err(at("step must be more than 0".into()));
            }
        }
        if spec.kind == OptionKind::Choice {
            if spec.choices.is_empty() || spec.choices.len() > 32 {
                return Err(at("a choice option has 1 to 32 choices".into()));
            }
            for c in &spec.choices {
                if c.value.is_empty() || c.label.trim().is_empty() {
                    return Err(at("each choice has a value and a label".into()));
                }
            }
        } else if !spec.choices.is_empty() {
            return Err(at("choices are for choice options".into()));
        }
        if !matches!(spec.kind, OptionKind::Text | OptionKind::List)
            && (spec.max_len.is_some() || !spec.placeholder.is_empty())
        {
            return Err(at("placeholder and max_len are for text and list options".into()));
        }
        if spec.max_len.is_some_and(|n| n == 0 || n > MAX_TEXT) {
            return Err(at(format!("max_len: 1 to {MAX_TEXT}")));
        }
        spec.check(&spec.default).map_err(|e| at(format!("default: {e}")))?;
    }
    Ok(())
}

impl OptionSpec {
    fn max_len(&self) -> usize {
        self.max_len.unwrap_or(MAX_TEXT).min(MAX_TEXT)
    }

    /// The value if it fits this option, normalised (a whole number of a
    /// number option as a float, a slider's value on its step).
    pub fn check(&self, v: &Value) -> Result<Value, String> {
        let text_ok = |s: &str| -> Result<(), String> {
            if s.chars().count() > self.max_len() {
                Err(format!("at most {} characters", self.max_len()))
            } else if s.chars().any(|c| c.is_control() && c != '\t') {
                Err("no control characters".into())
            } else {
                Ok(())
            }
        };
        match self.kind {
            OptionKind::Toggle => v.as_bool().map(Value::Boolean).ok_or_else(|| "true or false".into()),
            OptionKind::Number | OptionKind::Slider => {
                let n = v
                    .as_float()
                    .or_else(|| v.as_integer().map(|i| i as f64))
                    .ok_or("a number")?;
                let (min, max) = (self.min.unwrap_or(f64::MIN), self.max.unwrap_or(f64::MAX));
                if !(min..=max).contains(&n) {
                    return Err(format!("{} to {}", show_num(min), show_num(max)));
                }
                if n.fract() == 0.0 && self.step.is_none_or(|s| s.fract() == 0.0) && n.abs() < 1e15 {
                    Ok(Value::Integer(n as i64))
                } else {
                    Ok(Value::Float(n))
                }
            }
            OptionKind::Choice => {
                let s = v.as_str().ok_or("one of its choices")?;
                if self.choices.iter().any(|c| c.value == s) {
                    Ok(Value::String(s.to_owned()))
                } else {
                    Err(format!(
                        "one of {}",
                        self.choices
                            .iter()
                            .map(|c| c.value.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    ))
                }
            }
            OptionKind::Text => {
                let s = v.as_str().ok_or("a text")?;
                text_ok(s)?;
                Ok(Value::String(s.to_owned()))
            }
            OptionKind::List => {
                let a = v.as_array().ok_or("a list of texts")?;
                if a.len() > MAX_LIST {
                    return Err(format!("at most {MAX_LIST} lines"));
                }
                let mut out = Vec::new();
                for x in a {
                    let s = x.as_str().ok_or("a list of texts")?;
                    text_ok(s)?;
                    out.push(Value::String(s.to_owned()));
                }
                Ok(Value::Array(out))
            }
        }
    }

    /// A value typed as words (`msg settings set ID WORDS…`).
    pub fn parse(&self, text: &str) -> Result<Value, String> {
        let t = text.trim();
        let v = match self.kind {
            OptionKind::Toggle => Value::Boolean(match t.to_ascii_lowercase().as_str() {
                "on" | "true" | "yes" | "1" => true,
                "off" | "false" | "no" | "0" => false,
                _ => return Err(format!("“{t}” is not on or off")),
            }),
            OptionKind::Number | OptionKind::Slider => {
                Value::Float(t.parse::<f64>().map_err(|_| format!("“{t}” is not a number"))?)
            }
            OptionKind::Choice => {
                let c = self
                    .choices
                    .iter()
                    .find(|c| c.value == t || c.label.eq_ignore_ascii_case(t))
                    .ok_or_else(|| format!("“{t}” is not one of its choices"))?;
                Value::String(c.value.clone())
            }
            OptionKind::Text => Value::String(text.to_owned()),
            OptionKind::List => {
                // One line per value; an array (TOML's, or JSON's: the same
                // for a list of texts) is taken too.
                if t.starts_with('[') {
                    let mut doc: toml::Table = format!("v = {t}")
                        .parse()
                        .map_err(|_| "not a list of texts".to_owned())?;
                    let a = doc.remove("v").and_then(|v| v.as_array().cloned()).ok_or("a list")?;
                    Value::Array(
                        a.iter()
                            .map(|x| x.as_str().map(|s| Value::String(s.to_owned())).ok_or("a list of texts"))
                            .collect::<Result<_, _>>()?,
                    )
                } else {
                    Value::Array(
                        t.lines()
                            .map(str::trim)
                            .filter(|l| !l.is_empty())
                            .map(|l| Value::String(l.to_owned()))
                            .collect(),
                    )
                }
            }
        };
        self.check(&v)
    }

    /// The value for a person.
    pub fn show(&self, v: &Value) -> String {
        match (self.kind, v) {
            (OptionKind::Toggle, Value::Boolean(b)) => if *b { "On" } else { "Off" }.into(),
            (OptionKind::Choice, Value::String(s)) => self
                .choices
                .iter()
                .find(|c| &c.value == s)
                .map_or_else(|| s.clone(), |c| c.label.clone()),
            (OptionKind::Number | OptionKind::Slider, v) => {
                let n = v.as_float().or_else(|| v.as_integer().map(|i| i as f64)).unwrap_or(0.0);
                if self.unit.is_empty() {
                    show_num(n)
                } else {
                    format!("{} {}", show_num(n), self.unit)
                }
            }
            (OptionKind::Text, Value::String(s)) if s.is_empty() => "Not set".into(),
            (OptionKind::Text, Value::String(s)) => s.clone(),
            (OptionKind::List, Value::Array(a)) => match a.len() {
                0 => "None".into(),
                1 => "1 line".into(),
                n => format!("{n} lines"),
            },
            (_, v) => v.to_string(),
        }
    }
}

fn show_num(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        format!("{}", n as i64)
    } else {
        format!("{n}")
    }
}

/// Whose options, and where their values are kept in `victi.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Owner {
    /// `[plugins.options.ID]`; rows `plugin:ID:KEY`.
    Plugin(String),
    /// `[look.options.ID]`; rows `look:ID:KEY` (for the look side, §12).
    Look(String),
}

impl Owner {
    /// The table of `victi.toml` holding the values.
    pub fn path(&self) -> KeyPath {
        let s = |x: &str| Seg::Key(x.to_owned());
        match self {
            Owner::Plugin(id) => KeyPath(vec![s("plugins"), s("options"), s(id)]),
            Owner::Look(id) => KeyPath(vec![s("look"), s("options"), s(id)]),
        }
    }

    /// The prefix of its rows' ids.
    pub fn prefix(&self) -> String {
        match self {
            Owner::Plugin(id) => format!("plugin:{id}:"),
            Owner::Look(id) => format!("look:{id}:"),
        }
    }

    /// The page its rows are on.
    pub fn page(&self) -> &'static str {
        match self {
            Owner::Plugin(_) => "plugins",
            Owner::Look(_) => "appearance",
        }
    }

    fn key_text(&self) -> String {
        match self {
            Owner::Plugin(id) => format!("plugins.options.{}", quote_key(id)),
            Owner::Look(id) => format!("look.options.{}", quote_key(id)),
        }
    }
}

fn quote_key(k: &str) -> String {
    if k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
        k.to_owned()
    } else {
        format!("\"{k}\"")
    }
}

/// The values in effect: each option's given value when it fits, else its
/// default; and what did not fit, said (the default is used for it). Keys
/// the schema does not have are said too, and left in the file.
pub fn values(schema: &Schema, given: Option<&toml::Table>) -> (BTreeMap<String, Value>, Vec<String>) {
    let mut out = BTreeMap::new();
    let mut notes = Vec::new();
    for (key, spec) in schema {
        let v = match given.and_then(|t| t.get(key)) {
            Some(v) => match spec.check(v) {
                Ok(v) => v,
                Err(e) => {
                    notes.push(format!("{key}: {e}; its default is used"));
                    spec.check(&spec.default).unwrap_or_else(|_| spec.default.clone())
                }
            },
            None => spec.check(&spec.default).unwrap_or_else(|_| spec.default.clone()),
        };
        out.insert(key.clone(), v);
    }
    if let Some(t) = given {
        for k in t.keys().filter(|k| !schema.contains_key(*k)) {
            notes.push(format!("{k}: not an option of it"));
        }
    }
    (out, notes)
}

/// The rows of an owner's options, in the schema's order of keys,
/// `section` their card's title.
pub fn rows(owner: &Owner, schema: &Schema, given: Option<&toml::Table>, section: &str) -> Vec<Row> {
    let (vals, _) = values(schema, given);
    schema
        .iter()
        .map(|(key, spec)| {
            let mut r = Row::blank(
                format!("{}{key}", owner.prefix()),
                owner.page(),
                section,
                spec.kind.row_kind(),
                &spec.label,
            );
            r.help = spec.help.clone();
            r.min = spec.min;
            r.max = spec.max;
            r.step = spec.step.or(match spec.kind {
                OptionKind::Number | OptionKind::Slider => Some(1.0),
                _ => None,
            });
            r.decimals = spec.step.map_or(0, |s| {
                let t = format!("{s}");
                t.split_once('.').map_or(0, |(_, d)| d.len())
            });
            r.unit = spec.unit.clone();
            r.choices = spec
                .choices
                .iter()
                .map(|c| Choice {
                    value: c.value.clone(),
                    label: c.label.clone(),
                })
                .collect();
            let v = vals.get(key).cloned();
            r.shown = v.as_ref().map(|v| spec.show(v)).unwrap_or_default();
            if let Some(Value::Array(a)) = &v {
                r.items = a
                    .iter()
                    .map(|x| Item {
                        value: x.clone(),
                        label: x.as_str().unwrap_or("").to_owned(),
                        help: String::new(),
                    })
                    .collect();
                r.ordered = true;
            }
            r.modified = given
                .and_then(|t| t.get(key))
                .is_some_and(|g| spec.check(g).ok() != spec.check(&spec.default).ok());
            r.value = v;
            r.default = Some(spec.default.clone());
            r.placeholder = spec.placeholder.clone();
            r.file = FileKind::Victi.file_name();
            r.key = format!("{}.{key}", owner.key_text());
            r.settled()
        })
        .collect()
}

/// The given values of an owner, as `victi.toml` has them now.
pub fn given(store: &Store, owner: &Owner) -> Option<toml::Table> {
    let doc = store.doc(FileKind::Victi);
    doc.value_at(&owner.path()).and_then(|v| v.as_table().cloned())
}

/// Sets option `key` from words, checked against the schema, written into
/// `victi.toml` (taken out when it is the default).
pub fn set(store: &mut Store, owner: &Owner, schema: &Schema, key: &str, text: &str) -> Result<Row, String> {
    let spec = schema.get(key).ok_or_else(|| format!("no option {key}"))?;
    store.doc_mut(FileKind::Victi).reload();
    let v = spec.parse(text)?;
    let path = owner.path().join(key);
    let what = format!("{}: {}", spec.label, spec.show(&v));
    let op = if spec.check(&spec.default).ok().as_ref() == Some(&v) {
        Op::Remove(path)
    } else {
        Op::Set(path, v)
    };
    store
        .apply(FileKind::Victi, &op, &what)
        .map_err(|r| crate::settings::iface::refused(FileKind::Victi, r))?;
    row(store, owner, schema, key)
}

/// Option `key` back to its default.
pub fn reset(store: &mut Store, owner: &Owner, schema: &Schema, key: &str) -> Result<Row, String> {
    let spec = schema.get(key).ok_or_else(|| format!("no option {key}"))?;
    store.doc_mut(FileKind::Victi).reload();
    let path = owner.path().join(key);
    if store.doc(FileKind::Victi).sets(&path) {
        store
            .apply(FileKind::Victi, &Op::Remove(path), &format!("{}: default", spec.label))
            .map_err(|r| crate::settings::iface::refused(FileKind::Victi, r))?;
    }
    row(store, owner, schema, key)
}

/// One option's row as the file now is.
pub fn row(store: &Store, owner: &Owner, schema: &Schema, key: &str) -> Result<Row, String> {
    let g = given(store, owner);
    rows(owner, schema, g.as_ref(), "")
        .into_iter()
        .find(|r| r.id == format!("{}{key}", owner.prefix()))
        .ok_or_else(|| format!("no option {key}"))
}

/// `plugin:ID:KEY`: the installed plugin's owner, schema and key; `None`
/// for a row id that is not a plugin's option.
pub fn plugin_option(row_id: &str) -> Option<Result<(Owner, Schema, String), String>> {
    let rest = row_id.strip_prefix("plugin:")?;
    let (id, key) = rest.rsplit_once(':')?;
    Some(crate::plugin::find(id).and_then(|p| {
        if p.manifest.options.contains_key(key) {
            Ok((Owner::Plugin(id.to_owned()), p.manifest.options, key.to_owned()))
        } else {
            Err(format!("{} has no option {key}", p.manifest.plugin.name))
        }
    }))
}

/// The rows of an installed plugin's options (`settings rows plugin:ID`).
pub fn plugin_rows(store: &Store, id: &str) -> Result<Vec<Row>, String> {
    let p = crate::plugin::find(id)?;
    let owner = Owner::Plugin(id.to_owned());
    let g = given(store, &owner);
    Ok(rows(&owner, &p.manifest.options, g.as_ref(), &p.manifest.plugin.name))
}

/// `look:ID:KEY`: the installed look's owner, schema and key; `None` for a
/// row id that is not a look's option.
pub fn look_option(row_id: &str) -> Option<Result<(Owner, Schema, String), String>> {
    let rest = row_id.strip_prefix("look:")?;
    let (id, key) = rest.rsplit_once(':')?;
    // A derived look's options are its base's, with its defaults.
    Some(crate::look::derived::find_effective(id).and_then(|l| {
        if l.manifest.options.contains_key(key) {
            Ok((Owner::Look(id.to_owned()), l.manifest.options, key.to_owned()))
        } else {
            Err(format!("{} has no option {key}", l.manifest.look.name))
        }
    }))
}

/// A plugin's or a look's option (`plugin:ID:KEY`, `look:ID:KEY`).
pub fn any_option(row_id: &str) -> Option<Result<(Owner, Schema, String), String>> {
    plugin_option(row_id).or_else(|| look_option(row_id))
}

/// The rows of an installed look's options, under its name.
pub fn look_rows(store: &Store, id: &str) -> Result<Vec<Row>, String> {
    let l = crate::look::derived::find_effective(id)?;
    let owner = Owner::Look(id.to_owned());
    let g = given(store, &owner);
    Ok(rows(&owner, &l.manifest.options, g.as_ref(), &l.manifest.look.name))
}

/// The values in effect of an owner's options as they are in a parsed
/// `victi.toml` (`shared`): what a program hands its scenes.
pub fn values_in(shared: &crate::SharedConfig, owner: &Owner, schema: &Schema) -> BTreeMap<String, Value> {
    let given = match owner {
        Owner::Plugin(id) => shared.plugins.options.get(id),
        Owner::Look(id) => shared.look.options.get(id),
    };
    values(schema, given).0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn schema(text: &str) -> Schema {
        #[derive(Deserialize)]
        struct M {
            options: Schema,
        }
        toml::from_str::<M>(text).unwrap().options
    }

    const WEATHER: &str = r#"
[options.location]
kind = "text"
label = "Place"
default = ""
[options.units]
kind = "choice"
label = "Units"
choices = [{ value = "metric", label = "Celsius" }, { value = "imperial", label = "Fahrenheit" }]
default = "metric"
[options.every]
kind = "slider"
label = "Every"
min = 10
max = 120
step = 5
unit = "min"
default = 30
[options.show]
kind = "toggle"
label = "Show the temperature"
default = true
[options.places]
kind = "list"
label = "More places"
default = []
"#;

    /// A choice of more than four is a drop-down row, in every program
    /// that draws the settings interface's rows; four or fewer stay a row
    /// of segments.
    #[test]
    fn a_choice_of_more_than_four_drops_down() {
        let five = schema(
            "[options.c]\nkind = \"choice\"\nlabel = \"C\"\ndefault = \"a\"\n\
             choices = [{ value = \"a\", label = \"A\" }, { value = \"b\", label = \"B\" }, { value = \"c\", label = \"C\" }, \
             { value = \"d\", label = \"D\" }, { value = \"e\", label = \"E\" }]",
        );
        let owner = Owner::Plugin("p".into());
        let r = &rows(&owner, &five, None, "")[0];
        assert!(r.menu && r.kind == "choice", "{r:?}");
        let two = schema(WEATHER);
        for r in rows(&owner, &two, None, "") {
            assert!(!r.menu, "{r:?}");
        }
    }

    #[test]
    fn a_schema_is_checked() {
        validate(&schema(WEATHER)).unwrap();
        let bad = [
            (
                "[options.A]\nkind = \"toggle\"\nlabel = \"x\"\ndefault = true",
                "a name",
            ),
            ("[options.a]\nkind = \"toggle\"\nlabel = \"x\"\ndefault = 3", "default"),
            (
                "[options.a]\nkind = \"number\"\nlabel = \"x\"\ndefault = 3",
                "min and max",
            ),
            (
                "[options.a]\nkind = \"number\"\nlabel = \"x\"\nmin = 0\nmax = 2\ndefault = 3",
                "0 to 2",
            ),
            (
                "[options.a]\nkind = \"choice\"\nlabel = \"x\"\ndefault = \"q\"",
                "1 to 32",
            ),
            ("[options.a]\nkind = \"text\"\nlabel = \"\"\ndefault = \"\"", "label"),
            (
                "[options.a]\nkind = \"toggle\"\nlabel = \"x\"\nunit = \"px\"\ndefault = true",
                "number and slider",
            ),
        ];
        for (text, why) in bad {
            let e = validate(&schema(text)).unwrap_err();
            assert!(e.contains(why), "{text}: {e}");
        }
        assert!(
            toml::from_str::<toml::Table>("[options.a]\nkind = \"toggle\"\nlabel = \"x\"\ndefault = true\ncolor = 1")
                .is_ok()
        );
        #[derive(Deserialize)]
        #[allow(dead_code)]
        struct M {
            options: Schema,
        }
        assert!(
            toml::from_str::<M>("[options.a]\nkind = \"toggle\"\nlabel = \"x\"\ndefault = true\ncolor = 1").is_err()
        );
    }

    #[test]
    fn values_fall_back_to_defaults_and_say_why() {
        let s = schema(WEATHER);
        let given: toml::Table = toml::from_str("units = \"kelvin\"\nlocation = \"Lisbon\"\nextra = 1").unwrap();
        let (v, notes) = values(&s, Some(&given));
        assert_eq!(v["location"], Value::String("Lisbon".into()));
        assert_eq!(v["units"], Value::String("metric".into()));
        assert_eq!(v["every"], Value::Integer(30));
        assert_eq!(notes.len(), 2, "{notes:?}");
    }

    #[test]
    fn words_are_parsed_by_kind() {
        let s = schema(WEATHER);
        assert_eq!(s["show"].parse("off").unwrap(), Value::Boolean(false));
        assert_eq!(
            s["units"].parse("Fahrenheit").unwrap(),
            Value::String("imperial".into())
        );
        assert_eq!(s["every"].parse("45").unwrap(), Value::Integer(45));
        assert!(s["every"].parse("500").is_err());
        assert_eq!(
            s["places"].parse("Porto\nFaro\n").unwrap(),
            Value::Array(vec![Value::String("Porto".into()), Value::String("Faro".into())])
        );
        assert!(s["location"].parse("a\u{7}b").is_err());
    }

    #[test]
    fn rows_are_set_and_reset_in_victi_toml() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("victi.toml"), "version = 1\n# mine\n").unwrap();
        let mut store = Store::open(dir.path());
        let s = schema(WEATHER);
        let owner = Owner::Plugin("org.example.weather".into());
        let rs = rows(&owner, &s, None, "Weather");
        assert_eq!(rs.len(), 5);
        let loc = rs
            .iter()
            .find(|r| r.id == "plugin:org.example.weather:location")
            .unwrap();
        assert_eq!(loc.kind, "text");
        assert_eq!(loc.page, "plugins");
        assert_eq!(loc.shown, "Not set");
        let r = set(&mut store, &owner, &s, "location", "Lisbon").unwrap();
        assert_eq!(r.value, Some(Value::String("Lisbon".into())));
        assert!(r.modified);
        let text = std::fs::read_to_string(dir.path().join("victi.toml")).unwrap();
        assert!(text.contains("# mine"), "{text}");
        let back: crate::SharedConfig = crate::load_str(std::path::Path::new("victi.toml"), &text).unwrap();
        assert_eq!(
            back.plugins.options["org.example.weather"]["location"],
            Value::String("Lisbon".into())
        );
        assert!(set(&mut store, &owner, &s, "units", "kelvin").is_err());
        // The default again: the key leaves the file.
        set(&mut store, &owner, &s, "units", "imperial").unwrap();
        let r = reset(&mut store, &owner, &s, "units").unwrap();
        assert!(!r.modified);
        let text = std::fs::read_to_string(dir.path().join("victi.toml")).unwrap();
        assert!(!text.contains("imperial"), "{text}");
    }
}
