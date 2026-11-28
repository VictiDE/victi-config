//! The typed content of each file.

pub mod metator;
pub mod shared;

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

/// A float (or integer) within `[min, max]`.
pub(crate) fn ranged<'de, D: Deserializer<'de>>(
    d: D,
    what: &str,
    min: f64,
    max: f64,
) -> Result<f64, D::Error> {
    let v = f64::deserialize(d)?;
    if v.is_finite() && (min..=max).contains(&v) {
        Ok(v)
    } else {
        Err(D::Error::custom(format!(
            "{what} must be between {min} and {max}, found {v}"
        )))
    }
}
