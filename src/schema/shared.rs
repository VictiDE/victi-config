//! `victi.toml`: appearance shared by every part of VictiDE.

use std::collections::BTreeMap;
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

/// The `[theme.palette]` table: colours for the window frames, each
/// `#rrggbb`. One that is not set takes what the scheme and the accent
/// give (the frames as they are without a palette). A shell that themes
/// itself (from a wallpaper, say) may push a palette of its own while it
/// runs (metator's `set-palette`), over this one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Palette {
    /// The frame's body (its glass is tinted with it).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub surface: Option<Color>,
    /// The title and the buttons' glyphs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<Color>,
    /// The outline of the focused window.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border_active: Option<Color>,
    /// The outline of the other windows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border_inactive: Option<Color>,
    /// Lit things: the shown tab of a tabbed column.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent: Option<Color>,
    /// The second hue: the tabs that are not shown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent2: Option<Color>,
    /// A window that asks for attention (its outline), and the close
    /// button under the pointer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub urgent: Option<Color>,
}

impl Palette {
    /// The names of the colours, as the file and `set-palette` write them.
    pub const NAMES: [&'static str; 7] = [
        "surface",
        "text",
        "border_active",
        "border_inactive",
        "accent",
        "accent2",
        "urgent",
    ];

    /// The colour named `name` (one of [`Palette::NAMES`]).
    pub fn get(&self, name: &str) -> Option<Color> {
        match name {
            "surface" => self.surface,
            "text" => self.text,
            "border_active" => self.border_active,
            "border_inactive" => self.border_inactive,
            "accent" => self.accent,
            "accent2" => self.accent2,
            "urgent" => self.urgent,
            _ => None,
        }
    }

    /// Sets the colour named `name`; false for a name that is none.
    pub fn set(&mut self, name: &str, color: Option<Color>) -> bool {
        let slot = match name {
            "surface" => &mut self.surface,
            "text" => &mut self.text,
            "border_active" => &mut self.border_active,
            "border_inactive" => &mut self.border_inactive,
            "accent" => &mut self.accent,
            "accent2" => &mut self.accent2,
            "urgent" => &mut self.urgent,
            _ => return false,
        };
        *slot = color;
        true
    }

    /// This palette with the colours `over` sets put over it.
    pub fn under(&self, over: &Palette) -> Palette {
        let mut p = *self;
        for name in Palette::NAMES {
            if let Some(c) = over.get(name) {
                p.set(name, Some(c));
            }
        }
        p
    }
}

/// The `[theme]` table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Theme {
    pub palette: Palette,
}

/// The `[look]` table: which look the desktop wears (victi-session's
/// docs/looks.md). `victi`, the default, is VictiDE's own.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LookConfig {
    /// A look's id: a slug or reverse-DNS (`victi-classic`, `org.example.aurora`).
    #[serde(deserialize_with = "look_id")]
    pub id: String,
    /// Each look's options as the person set them (`[look.options.ID]`,
    /// the look's `[options]`), checked against the look's schema where it
    /// is read (`crate::options::values`). An option left out has the
    /// look's default.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub options: BTreeMap<String, toml::Table>,
    /// Each look's arrangement as the person made it
    /// (`[look.arrangement.ID]`: a list of items per place, `hidden`),
    /// read by `crate::arrange::Arrangement::from_table`. Kept as written:
    /// a name the look no longer has is left out where it is worked out,
    /// not here, so it comes back with a look that has it again.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub arrangement: BTreeMap<String, toml::Table>,
}

impl Default for LookConfig {
    fn default() -> Self {
        LookConfig {
            id: crate::look::DEFAULT_ID.to_owned(),
            options: BTreeMap::new(),
            arrangement: BTreeMap::new(),
        }
    }
}

fn look_id<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let v = String::deserialize(d)?;
    if crate::look::manifest::valid_id(&v) {
        Ok(v)
    } else {
        Err(de::Error::custom(format!(
            "look id \"{v}\": lower-case letters, digits and '-' in dot-separated parts, at most 64 bytes"
        )))
    }
}

/// The `[plugins]` table: which plugins are on, and their options
/// (victi-session's docs/plugins.md, §2 and §8). Nothing enables a plugin
/// but the person.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PluginsConfig {
    /// The plugins enabled, by id, in the order they were enabled (search
    /// providers answer in this order).
    #[serde(deserialize_with = "plugin_ids", skip_serializing_if = "Vec::is_empty")]
    pub enabled: Vec<String>,
    /// Each plugin's options as the person set them (`[plugins.options.ID]`),
    /// checked against the plugin's schema where it is read.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub options: std::collections::BTreeMap<String, toml::Table>,
    /// The person's own keys for plugins' shortcuts (`[plugins.keys.ID]`,
    /// action = chord; "" removes it): over what each proposes
    /// (`plugin::keys::effective`).
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub keys: crate::plugin::keys::Overrides,
    /// Plugins whose key remaps and keyboard mode are turned off (Settings,
    /// Keyboard, "Plugins' keys"), though the plugin stays on.
    #[serde(deserialize_with = "plugin_ids", skip_serializing_if = "Vec::is_empty")]
    pub keys_off: Vec<String>,
}

impl PluginsConfig {
    pub fn is_enabled(&self, id: &str) -> bool {
        self.enabled.iter().any(|e| e == id)
    }

    /// Whether the plugin's remaps and keyboard mode are turned off.
    pub fn keys_off(&self, id: &str) -> bool {
        self.keys_off.iter().any(|e| e == id)
    }
}

fn plugin_ids<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    let v = Vec::<String>::deserialize(d)?;
    if v.len() > 256 {
        return Err(de::Error::custom("plugins: at most 256 plugins in a list"));
    }
    let mut seen = std::collections::BTreeSet::new();
    for id in &v {
        if !crate::look::manifest::valid_id(id) {
            return Err(de::Error::custom(format!(
                "plugin id \"{id}\": lower-case letters, digits and '-' in dot-separated parts, at most 64 bytes"
            )));
        }
        if !seen.insert(id) {
            return Err(de::Error::custom(format!("plugins: \"{id}\" is listed twice")));
        }
    }
    Ok(v)
}

/// The whole of `victi.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SharedConfig {
    #[serde(deserialize_with = "super::version")]
    pub version: u32,
    pub appearance: Appearance,
    /// The window frames' palette.
    pub theme: Theme,
    /// The look.
    pub look: LookConfig,
    /// The plugins enabled and their options.
    pub plugins: PluginsConfig,
}

impl Default for SharedConfig {
    fn default() -> Self {
        SharedConfig {
            version: super::default_version(),
            appearance: Appearance::default(),
            theme: Theme::default(),
            look: LookConfig::default(),
            plugins: PluginsConfig::default(),
        }
    }
}
