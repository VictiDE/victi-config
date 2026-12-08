//! Reading, validating and layering a file over the defaults.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::error::{ConfigError, ErrorKind};
use crate::schema::limen::LimenConfig;
use crate::schema::metator::MetatorConfig;
use crate::schema::shared::SharedConfig;
use crate::schema::shell::ShellConfig;
use crate::{CURRENT_VERSION, migrate};

/// A configuration file: its name in the config directory and its defaults.
pub trait ConfigFile: DeserializeOwned + Default + Clone + PartialEq + Send + 'static {
    /// File name inside the config directory.
    const FILE_NAME: &'static str;
    /// The shipped default file, with comments.
    const DEFAULTS_TOML: &'static str;
    /// The newest schema version of the file (`version = N`).
    const VERSION: u32 = CURRENT_VERSION;

    /// Where to report an error whose message names a place in the file but
    /// whose span is coarser (a byte offset in `source`).
    fn locate(_source: &str, _message: &str) -> Option<usize> {
        None
    }

    /// Reads what the file says as it was meant when it was written
    /// (`table` is the file as written, after migration), before
    /// [`ConfigFile::validate`].
    fn resolve(&mut self, _table: &toml::Table) {}

    /// Cross-field checks; `Err((message, byte offset in source))`.
    fn validate(&self, _source: &str) -> Result<(), (String, usize)> {
        Ok(())
    }
}

impl ConfigFile for SharedConfig {
    const FILE_NAME: &'static str = "victi.toml";
    const DEFAULTS_TOML: &'static str = include_str!("../defaults/victi.toml");
}

impl ConfigFile for MetatorConfig {
    const FILE_NAME: &'static str = "metator.toml";
    const DEFAULTS_TOML: &'static str = include_str!("../defaults/metator.toml");

    fn validate(&self, source: &str) -> Result<(), (String, usize)> {
        MetatorConfig::validate(self, source)
    }

    fn locate(source: &str, message: &str) -> Option<usize> {
        MetatorConfig::locate(source, message)
    }

    fn resolve(&mut self, table: &toml::Table) {
        MetatorConfig::resolve(self, table)
    }
}

impl ConfigFile for LimenConfig {
    const FILE_NAME: &'static str = "limen.toml";
    const DEFAULTS_TOML: &'static str = include_str!("../defaults/limen.toml");

    fn validate(&self, source: &str) -> Result<(), (String, usize)> {
        LimenConfig::validate(self, source)
    }
}

impl ConfigFile for ShellConfig {
    const FILE_NAME: &'static str = "shell.toml";
    const DEFAULTS_TOML: &'static str = include_str!("../defaults/shell.toml");
    const VERSION: u32 = crate::SHELL_VERSION;

    fn validate(&self, source: &str) -> Result<(), (String, usize)> {
        ShellConfig::validate(self, source)
    }

    fn resolve(&mut self, table: &toml::Table) {
        ShellConfig::resolve(self, table)
    }
}

/// What a writer starts a file from when there is none yet: what the file
/// is for (the first lines of the default file), where to read every
/// default, and `version = N`. The first change then writes only itself
/// under it; every key left out keeps its default, and a default that
/// changes in a later release reaches the person.
pub fn new_file_text<C: ConfigFile>() -> String {
    let stem = C::FILE_NAME.trim_end_matches(".toml");
    let mut out = String::new();
    for line in C::DEFAULTS_TOML.lines() {
        if !line.starts_with('#') || line.starts_with("# Every key is optional") {
            break;
        }
        out.push_str(line);
        out.push('\n');
    }
    out.push_str(&format!(
        "# Every key is optional; what is missing takes its default\n\
         # (`victi-config defaults {stem}` prints them all, with what each does).\n\
         # Unknown keys are an error, so a typo is noticed.\n\nversion = {}\n",
        C::VERSION
    ));
    out
}

/// `$XDG_CONFIG_HOME/victi`, or `~/.config/victi`.
pub fn config_dir() -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = var("XDG_CONFIG_HOME")
        .filter(|p| p.is_absolute())
        .or_else(|| var("HOME").map(|h| h.join(".config")))?;
    Some(base.join("victi"))
}

/// Reads `<dir>/<T::FILE_NAME>`. A missing file means defaults.
pub fn load_dir<T: ConfigFile>(dir: &Path) -> Result<T, ConfigError> {
    load_file(&dir.join(T::FILE_NAME))
}

/// Reads and validates one file. A missing file means defaults.
pub fn load_file<T: ConfigFile>(path: &Path) -> Result<T, ConfigError> {
    match fs::read_to_string(path) {
        Ok(source) => load_str(path, &source),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(ConfigError::new(path, ErrorKind::Io, e.to_string())),
    }
}

#[derive(Deserialize)]
struct Probe {
    version: Option<toml::Spanned<i64>>,
}

/// Validates `source` (named `path` in errors) and layers it over the defaults.
pub fn load_str<T: ConfigFile>(path: &Path, source: &str) -> Result<T, ConfigError> {
    if let Err(e) = source.parse::<toml::Table>() {
        let mut err = ConfigError::from_toml(path, source, &e);
        err.kind = ErrorKind::Syntax;
        return Err(err);
    }
    let probe: Probe = toml::from_str(source).map_err(|e| ConfigError::from_toml(path, source, &e))?;

    let migrated;
    let mut source = source;
    if let Some(v) = probe.version {
        let found = *v.as_ref();
        let at = |kind, msg: String| ConfigError::at_offset(path, source, v.span().start, kind, msg);
        let newest = T::VERSION;
        if found > i64::from(newest) {
            return Err(at(
                ErrorKind::UnsupportedVersion {
                    found,
                    supported: newest,
                },
                format!("this file is version {found}, but only versions up to {newest} are supported; update VictiDE"),
            ));
        }
        // The common chain (migrate.rs). A file with a version of its own
        // above it (shell.toml) reads its older versions itself, from the
        // file as written (`ConfigFile::resolve`), so errors keep their lines.
        if found < i64::from(CURRENT_VERSION) {
            migrated = migrate::migrate_source(source, found).map_err(|m| at(ErrorKind::Migration, m))?;
            source = &migrated;
        }
    }

    let mut value: T = toml::from_str(source).map_err(|e| {
        let mut err = ConfigError::from_toml(path, source, &e);
        if let Some(offset) = T::locate(source, &err.message) {
            err = ConfigError::at_offset(path, source, offset, err.kind, err.message);
        }
        err
    })?;
    if let Ok(table) = source.parse::<toml::Table>() {
        value.resolve(&table);
    }
    value
        .validate(source)
        .map_err(|(message, offset)| ConfigError::at_offset(path, source, offset, ErrorKind::Invalid, message))?;
    Ok(value)
}
