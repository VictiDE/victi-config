//! `[[suggest]]`: a setting a look offers. Checked here against the file's
//! schema (the value set into the default file must load); written by
//! Settings only when the person ticks it.

use std::path::Path;

use super::manifest::Suggest;
use crate::{LimenConfig, MetatorConfig, SharedConfig, ShellConfig};

/// Sets `key` (a dotted path) to `value` in `table`, making tables on the way.
pub fn set_path(table: &mut toml::Table, key: &str, value: toml::Value) -> Result<(), String> {
    let parts: Vec<&str> = key.split('.').collect();
    let (last, head) = parts.split_last().ok_or("an empty key")?;
    let mut t = table;
    for p in head {
        let entry = t
            .entry((*p).to_owned())
            .or_insert_with(|| toml::Value::Table(toml::Table::new()));
        t = entry
            .as_table_mut()
            .ok_or_else(|| format!("{key}: {p} is not a table"))?;
    }
    t.insert((*last).to_owned(), value);
    Ok(())
}

/// A suggestion of one key binding: `file = "metator.toml"`, `key =
/// "bindings"`, `value` one entry of `[[bindings]]` (a table with its
/// `chord`), which is added, or takes the place of the binding of the same
/// chord. Its chord, or None for any other suggestion.
pub fn binding_chord(s: &Suggest) -> Result<Option<String>, String> {
    if s.file != "metator.toml" || s.key != "bindings" {
        return Ok(None);
    }
    let chord = s
        .value
        .as_table()
        .and_then(|t| t.get("chord"))
        .and_then(toml::Value::as_str)
        .ok_or("suggest metator.toml bindings: one binding, a table with its chord")?;
    Ok(Some(chord.to_owned()))
}

/// metator's actions that switch the window-management mode or the
/// tiling layout: a look's binding never takes the place of one.
pub const MODE_ACTIONS: &[&str] = &[
    "toggle-mode",
    "set-mode",
    "next-layout",
    "previous-layout",
    "set-layout",
];

/// Whether the suggestion is a key and value its file accepts.
pub fn check(s: &Suggest) -> Result<(), String> {
    let defaults = match s.file.as_str() {
        "victi.toml" => <SharedConfig as crate::ConfigFile>::DEFAULTS_TOML,
        "shell.toml" => <ShellConfig as crate::ConfigFile>::DEFAULTS_TOML,
        "metator.toml" => <MetatorConfig as crate::ConfigFile>::DEFAULTS_TOML,
        "limen.toml" => <LimenConfig as crate::ConfigFile>::DEFAULTS_TOML,
        other => return Err(format!("suggest: {other} is not a settings file")),
    };
    if s.file == "victi.toml" && s.key.starts_with("look") {
        return Err("suggest: a look does not choose the look".into());
    }
    let mut table: toml::Table = defaults.parse().map_err(|e| format!("{e}"))?;
    if let Some(chord) = binding_chord(s)? {
        // The window-management modes and layouts keep their keys: a look
        // that took Super+Space for its launcher left the person no way to
        // switch modes (seen in use, 2026-12-07).
        let list = table.get("bindings").and_then(toml::Value::as_array);
        let taken = list.into_iter().flatten().find(|b| {
            b.get("chord").and_then(toml::Value::as_str) == Some(chord.as_str())
                && b.get("action")
                    .and_then(toml::Value::as_str)
                    .is_some_and(|a| MODE_ACTIONS.contains(&a))
        });
        if let Some(b) = taken {
            return Err(format!(
                "suggest metator.toml bindings: {chord} is {}: a look does not take the keys that switch the window-management mode or layout",
                b.get("action").and_then(toml::Value::as_str).unwrap_or("")
            ));
        }
        // One key binding, added to the list (in place of the one of the
        // same chord): the file's list replaces every default, so the value
        // is never the whole list.
        let list = table
            .entry("bindings")
            .or_insert_with(|| toml::Value::Array(Vec::new()))
            .as_array_mut()
            .ok_or("metator.toml: bindings is not a list")?;
        list.retain(|b| b.get("chord").and_then(toml::Value::as_str) != Some(chord.as_str()));
        list.push(s.value.clone());
    } else {
        set_path(&mut table, &s.key, s.value.clone())?;
    }
    let text = toml::to_string(&table).map_err(|e| e.to_string())?;
    let path = Path::new(&s.file);
    let r = match s.file.as_str() {
        "victi.toml" => crate::load_str::<SharedConfig>(path, &text).map(|_| ()),
        "shell.toml" => crate::load_str::<ShellConfig>(path, &text).map(|_| ()),
        "metator.toml" => crate::load_str::<MetatorConfig>(path, &text).map(|_| ()),
        _ => crate::load_str::<LimenConfig>(path, &text).map(|_| ()),
    };
    r.map_err(|e| format!("suggest {} {}: {}", s.file, s.key, e.message))
}

/// A key binding a look's suggestion took the place of, so that the person
/// gets theirs back when the look goes (`look revert`, another look, the
/// trial turned back). Kept in `$XDG_STATE_HOME/victi/look-bindings.toml`:
/// Settings adds one when the person ticks a binding suggestion, the
/// supervisor gives the bindings back when it applies another look.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Replaced {
    /// The look whose suggestion it was.
    pub look: String,
    pub chord: String,
    /// The binding the suggestion wrote.
    pub written: toml::Value,
    /// The person's binding of that chord before, if there was one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was: Option<toml::Value>,
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Ledger {
    #[serde(default)]
    pub replaced: Vec<Replaced>,
}

impl Ledger {
    pub fn path() -> Option<std::path::PathBuf> {
        super::approvals::state_dir().map(|d| d.join("look-bindings.toml"))
    }

    pub fn load(path: &Path) -> Ledger {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| toml::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        let text = toml::to_string(self).map_err(std::io::Error::other)?;
        let tmp = path.with_extension(format!("toml.{}", std::process::id()));
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, path)
    }

    /// Adds a binding the look `look` wrote in place of `was` (the first
    /// record of a chord is kept: what the person had before any look).
    pub fn record(&mut self, look: &str, written: &toml::Value, was: Option<&toml::Value>) {
        let Some(chord) = written.get("chord").and_then(toml::Value::as_str) else {
            return;
        };
        if let Some(r) = self.replaced.iter_mut().find(|r| r.chord == chord) {
            r.look = look.to_owned();
            r.written = written.clone();
            return;
        }
        self.replaced.push(Replaced {
            look: look.to_owned(),
            chord: chord.to_owned(),
            written: written.clone(),
            was: was.cloned(),
        });
    }

    /// What to do to `bindings` (metator.toml's list) now that `look` is
    /// the look: for every binding written by another look and still as it
    /// wrote it, its index and the person's binding to put back (None: take
    /// it out, there was none). A binding the person changed since is
    /// theirs and stays. Every record of another look is dropped.
    pub fn restore(&mut self, look: &str, bindings: &[toml::Value]) -> Vec<(usize, Option<toml::Value>)> {
        let mut out = Vec::new();
        self.replaced.retain(|r| {
            if r.look == look {
                return true;
            }
            if let Some(i) = bindings.iter().position(|b| *b == r.written) {
                out.push((i, r.was.clone()));
            }
            false
        });
        out.sort_by_key(|(i, _)| std::cmp::Reverse(*i));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(file: &str, key: &str, value: toml::Value) -> Suggest {
        Suggest {
            file: file.into(),
            key: key.into(),
            value,
            why: String::new(),
        }
    }

    #[test]
    fn a_suggestion_must_be_valid_for_its_file() {
        assert!(check(&s("shell.toml", "bar.position", toml::Value::String("bottom".into()))).is_ok());
        assert!(check(&s("shell.toml", "bar.position", toml::Value::String("left".into()))).is_err());
        assert!(check(&s("shell.toml", "bar.no_such_key", toml::Value::Integer(1))).is_err());
        assert!(
            check(&s(
                "victi.toml",
                "appearance.accent",
                toml::Value::String("#ff8800".into())
            ))
            .is_ok()
        );
        assert!(check(&s("victi.toml", "look.id", toml::Value::String("x".into()))).is_err());
        assert!(check(&s("metator.toml", "fixed_workspaces.count", toml::Value::Integer(10))).is_ok());
    }

    #[test]
    fn a_key_binding_is_suggested_one_at_a_time() {
        let b: toml::Value = toml::from_str(
            "chord = \"Super+B\"\naction = \"spawn\"\ncommand = [\"scaena\", \"--say\", \"vitreus\", \"emit wp_picker_toggle\"]\n",
        )
        .unwrap();
        let one = s("metator.toml", "bindings", b.clone());
        assert!(check(&one).is_ok());
        assert_eq!(binding_chord(&one).unwrap().as_deref(), Some("Super+B"));
        // A whole list is not one binding; nor is a binding without its chord.
        assert!(check(&s("metator.toml", "bindings", toml::Value::Array(vec![b.clone()]))).is_err());
        let mut no_chord = b.as_table().unwrap().clone();
        no_chord.remove("chord");
        assert!(check(&s("metator.toml", "bindings", toml::Value::Table(no_chord))).is_err());
        // An action metator does not have.
        let mut bad = b.as_table().unwrap().clone();
        bad.insert("action".into(), toml::Value::String("no-such-action".into()));
        assert!(check(&s("metator.toml", "bindings", toml::Value::Table(bad))).is_err());
        assert_eq!(binding_chord(&s("shell.toml", "bindings", b)).unwrap(), None);
    }

    #[test]
    fn a_look_keeps_off_the_mode_keys() {
        for chord in ["Super+Space", "Super+Shift+Space", "Super+Ctrl+Space"] {
            let b: toml::Value = toml::from_str(&format!(
                "chord = \"{chord}\"\naction = \"spawn\"\ncommand = [\"scaena\", \"--say\", \"vitreus\", \"emit launch_toggle\"]\n"
            ))
            .unwrap();
            let e = check(&s("metator.toml", "bindings", b)).unwrap_err();
            assert!(e.contains("window-management mode"), "{chord}: {e}");
        }
    }
    #[test]
    fn the_person_s_bindings_come_back_when_the_look_goes() {
        let v = |t: &str| -> toml::Value { toml::from_str(t).unwrap() };
        let theirs = v("chord = \"Super+Space\"\naction = \"toggle-mode\"\n");
        let looks = v("chord = \"Super+Space\"\naction = \"spawn\"\ncommand = [\"x\"]\n");
        let new = v("chord = \"Super+B\"\naction = \"spawn\"\ncommand = [\"y\"]\n");
        let mut l = Ledger::default();
        l.record("vitreus", &looks, Some(&theirs));
        l.record("vitreus", &new, None);
        let list = vec![
            v("chord = \"Super+D\"\naction = \"spawn\"\n"),
            looks.clone(),
            new.clone(),
        ];
        // While the look is applied, nothing.
        assert!(l.clone().restore("vitreus", &list).is_empty());
        let mut back = l.clone();
        assert_eq!(back.restore("victi", &list), vec![(2, None), (1, Some(theirs.clone()))]);
        assert!(back.replaced.is_empty());
        // One the person changed since is theirs.
        let changed = vec![
            list[0].clone(),
            v("chord = \"Super+Space\"\naction = \"close-window\"\n"),
        ];
        let mut l2 = l.clone();
        assert!(l2.restore("victi", &changed).is_empty());
        assert!(l2.replaced.is_empty());
        // Ticked twice: what the person had first is what comes back.
        let mut l3 = l.clone();
        l3.record("vitreus", &looks, Some(&looks));
        assert_eq!(l3.replaced[0].was, Some(theirs));
    }
}
