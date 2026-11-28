//! `victi.toml`: appearance shared by every part of VictiDE.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

/// Light or dark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Scheme {
    Light,
    #[default]
    Dark,
}

/// An opaque colour written as `#rrggbb`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Color { r, g, b }
    }
}

impl FromStr for Color {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        let bad = || format!("expected a colour like \"#rrggbb\", found \"{s}\"");
        let hex = s.strip_prefix('#').ok_or_else(bad)?;
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(bad());
        }
        let p = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|_| bad());
        Ok(Color::rgb(p(0)?, p(2)?, p(4)?))
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
}

impl Serialize for Color {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?.parse().map_err(de::Error::custom)
    }
}

/// The `[appearance]` table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Appearance {
    pub scheme: Scheme,
    pub accent: Color,
    /// Font family name.
    pub font: String,
    /// Size in points, 6 to 96.
    #[serde(deserialize_with = "font_size")]
    pub font_size: f64,
    pub reduced_motion: bool,
    /// Materials become opaque and contrast rises.
    pub high_contrast: bool,
}

fn font_size<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    super::ranged(d, "font_size", 6.0, 96.0)
}

impl Default for Appearance {
    fn default() -> Self {
        Appearance {
            scheme: Scheme::Dark,
            accent: Color::rgb(0x5b, 0x8d, 0xef),
            font: "Inter".to_owned(),
            font_size: 11.0,
            reduced_motion: false,
            high_contrast: false,
        }
    }
}

/// The whole of `victi.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SharedConfig {
    #[serde(deserialize_with = "super::version")]
    pub version: u32,
    pub appearance: Appearance,
}

impl Default for SharedConfig {
    fn default() -> Self {
        SharedConfig {
            version: super::default_version(),
            appearance: Appearance::default(),
        }
    }
}
