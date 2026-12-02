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
    set_path(&mut table, &s.key, s.value.clone())?;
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
}
