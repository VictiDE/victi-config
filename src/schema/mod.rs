//! The typed content of each file.

pub mod corners;
pub mod effects;
pub mod features;
pub mod frames;
pub mod layout;
pub mod limen;
pub mod metator;
pub mod overview;
pub mod rules;
pub mod shared;
pub mod shell;
pub mod widgets;
pub mod workspaces;

use serde::de::{Deserialize, Deserializer, Error};

/// `version` of a file: only the current one is accepted after migration.
pub(crate) fn version<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    let v = i64::deserialize(d)?;
    if v == i64::from(crate::CURRENT_VERSION) {
        Ok(crate::CURRENT_VERSION)
    } else {
        Err(D::Error::custom(format!(
            "expected version = {}",
            crate::CURRENT_VERSION
        )))
    }
}

pub(crate) fn default_version() -> u32 {
    crate::CURRENT_VERSION
}

/// `version` of shell.toml: 1 (read as it was meant, `ShellConfig::resolve`)
/// or [`crate::SHELL_VERSION`]; the value kept is always the newest.
pub(crate) fn shell_version<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    let v = i64::deserialize(d)?;
    if (1..=i64::from(crate::SHELL_VERSION)).contains(&v) {
        Ok(crate::SHELL_VERSION)
    } else {
        Err(D::Error::custom(format!(
            "expected version = {} (or 1, from before)",
            crate::SHELL_VERSION
        )))
    }
}

/// A float (or integer) within `[min, max]`.
pub(crate) fn ranged<'de, D: Deserializer<'de>>(d: D, what: &str, min: f64, max: f64) -> Result<f64, D::Error> {
    let v = f64::deserialize(d)?;
    if v.is_finite() && (min..=max).contains(&v) {
        Ok(v)
    } else {
        Err(D::Error::custom(format!(
            "{what} must be between {min} and {max}, found {v}"
        )))
    }
}

/// An integer within `[min, max]`.
pub(crate) fn ranged_int<'de, D: Deserializer<'de>>(d: D, what: &str, min: u32, max: u32) -> Result<u32, D::Error> {
    let v = i64::deserialize(d)?;
    match u32::try_from(v) {
        Ok(n) if (min..=max).contains(&n) => Ok(n),
        _ => Err(D::Error::custom(format!(
            "{what} must be between {min} and {max}, found {v}"
        ))),
    }
}

/// A workspace number: counts from 1.
pub(crate) fn workspace_number<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    let v = i64::deserialize(d)?;
    match u32::try_from(v) {
        Ok(n) if n >= 1 => Ok(n),
        _ => Err(D::Error::custom(format!(
            "workspace counts from 1 (and must fit in 32 bits), found {v}"
        ))),
    }
}

/// A string that is not empty (spaces only do not count).
pub(crate) fn non_empty<'de, D: Deserializer<'de>>(d: D, what: &str) -> Result<String, D::Error> {
    let v = String::deserialize(d)?;
    if v.trim().is_empty() {
        Err(D::Error::custom(format!("{what} must not be empty")))
    } else {
        Ok(v)
    }
}

/// Like [`non_empty`], for an optional key.
pub(crate) fn non_empty_opt<'de, D: Deserializer<'de>>(d: D, what: &str) -> Result<Option<String>, D::Error> {
    non_empty(d, what).map(Some)
}

/// Byte offsets of the lines of `source` that start (after spaces) with `prefix`.
pub(crate) fn line_offsets(source: &str, prefix: &str) -> Vec<usize> {
    let mut out = Vec::new();
    let mut pos = 0;
    for line in source.split_inclusive('\n') {
        let t = line.trim_start();
        if t.starts_with(prefix) {
            out.push(pos + (line.len() - t.len()));
        }
        pos += line.len();
    }
    out
}
