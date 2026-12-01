//! `shell.toml`: `[widgets]`, the desktop widgets: what is placed on which
//! monitor's desktop, where, at which size, with which options, and the
//! widgets that would fetch something from the internet, which nothing does
//! until it is turned on here.
//!
//! The shell writes `[[widgets.item]]` itself (its edit mode, `victi-shell
//! msg widgets …`, Settings), keeping the file's comments and every other
//! table; a person may write them too. A `type` this version does not know
//! (a later version's, a widget since removed) is kept as it is: the shell
//! shows it as a plate that says so and can be removed, and never drops it
//! on its own.

use std::collections::BTreeMap;
use std::fmt;

use serde::de::{self, Deserializer};
use serde::{Deserialize, Serialize};

/// The sizes a widget comes in, in cells of the desktop grid (a cell is
/// 72 logical pixels, with 16 between two): small 2 × 2, medium 4 × 2, large
/// 4 × 4, extra large 6 × 4. Each type takes some of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, PartialOrd, Ord, Hash)]
#[serde(rename_all = "lowercase")]
pub enum WidgetSize {
    S,
    #[default]
    M,
    L,
    Xl,
}

impl WidgetSize {
    pub const ALL: [WidgetSize; 4] = [WidgetSize::S, WidgetSize::M, WidgetSize::L, WidgetSize::Xl];

    /// Its width and height in cells.
    pub fn cells(self) -> (u32, u32) {
        match self {
            WidgetSize::S => (2, 2),
            WidgetSize::M => (4, 2),
            WidgetSize::L => (4, 4),
            WidgetSize::Xl => (6, 4),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            WidgetSize::S => "s",
            WidgetSize::M => "m",
            WidgetSize::L => "l",
            WidgetSize::Xl => "xl",
        }
    }
}

impl fmt::Display for WidgetSize {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl std::str::FromStr for WidgetSize {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        WidgetSize::ALL
            .into_iter()
            .find(|z| z.name() == s.to_ascii_lowercase())
            .ok_or_else(|| format!("a widget's size is \"s\", \"m\", \"l\" or \"xl\", not \"{s}\""))
    }
}

/// One option of a widget: a switch, a number, a word or a list of words.
/// What each type reads, and its default, is the shell's (victi-shell's
/// `widgets` catalogue); an option a type does not know is kept and unused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum WidgetOption {
    Bool(bool),
    Int(i64),
    Text(String),
    List(Vec<String>),
}

/// A place on a desktop, in logical pixels from the output's top left
/// corner. The shell keeps a widget on its output whatever this says; the
/// file may say anything within ±100 000.
fn coordinate<'de, D: Deserializer<'de>>(d: D) -> Result<i64, D::Error> {
    let v = i64::deserialize(d)?;
    if (-100_000..=100_000).contains(&v) {
        Ok(v)
    } else {
        Err(de::Error::custom(format!(
            "a widget's x and y are between -100000 and 100000, found {v}"
        )))
    }
}

fn item_id<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let v = String::deserialize(d)?;
    if !v.is_empty() && v.len() <= 64 && v.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c)) {
        Ok(v)
    } else {
        Err(de::Error::custom(format!(
            "a widget's id is 1 to 64 letters, digits, '-' or '_', not \"{v}\""
        )))
    }
}

fn item_type<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let v = String::deserialize(d)?;
    if !v.is_empty() && v.len() <= 64 && v.chars().all(|c| c.is_ascii_alphanumeric() || "-_.:".contains(c)) {
        Ok(v)
    } else {
        Err(de::Error::custom(format!(
            "a widget's type is a name such as \"clock\" (letters, digits, '-', '_', '.', ':'), not \"{v}\""
        )))
    }
}

fn output_name<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    super::non_empty(d, "a widget's output")
}

/// `[[widgets.item]]`: one widget on one monitor's desktop.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WidgetItem {
    /// Its own name, unique in the file: what `victi-shell msg widgets
    /// remove ID` and the edit mode name it by.
    #[serde(deserialize_with = "item_id")]
    pub id: String,
    /// What it is: `clock`, `calendar`, `media`… (victi-shell's catalogue).
    #[serde(rename = "type", deserialize_with = "item_type")]
    pub kind: String,
    /// The monitor whose desktop it is on: its make and model as the
    /// compositor says them (`"Dell Inc. DELL U2720Q"`), so it follows the
    /// monitor to another connector and back; with two of one kind, or a
    /// monitor that does not say, its make and model and its connector
    /// (`"Dell Inc. DELL U2720Q DP-2"`), or the connector alone (`"DP-1"`).
    #[serde(deserialize_with = "output_name")]
    pub output: String,
    #[serde(deserialize_with = "coordinate")]
    pub x: i64,
    #[serde(deserialize_with = "coordinate")]
    pub y: i64,
    #[serde(default)]
    pub size: WidgetSize,
    /// What it shows and how (a clock's seconds, a calendar's first day of
    /// the week…); see the manual for each type's.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub options: BTreeMap<String, WidgetOption>,
}

/// How the weather widget says its figures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WeatherUnits {
    /// °C, km/h.
    #[default]
    Metric,
    /// °F, mph.
    Imperial,
}

/// `[widgets.weather]`: the weather from Open-Meteo (open-meteo.com, no
/// account, no key). It is the one widget that asks something of the
/// internet, so nothing is asked until `enabled = true` **and** a
/// `location` is written here: the place is never found out on its own
/// (no location service, no address lookup).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WeatherConfig {
    pub enabled: bool,
    /// A place as it is written: a town (`"Berlin"`, found through
    /// Open-Meteo's own place search) or `"52.52, 13.41"` (latitude,
    /// longitude, sent as they are).
    pub location: String,
    pub units: WeatherUnits,
}

impl Default for WeatherConfig {
    fn default() -> Self {
        WeatherConfig {
            enabled: false,
            location: String::new(),
            units: WeatherUnits::Metric,
        }
    }
}

impl WeatherConfig {
    /// Whether the shell may ask the internet for the weather.
    pub fn allowed(&self) -> bool {
        self.enabled && !self.location.trim().is_empty()
    }
}

fn grid<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    super::ranged_int(d, "grid", 1, 64)
}

/// `[widgets]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WidgetsConfig {
    /// Show the widgets. On by default: a desktop has none until one is
    /// added (the edit mode, Settings), and an output without widgets runs
    /// nothing. `false` hides them all and keeps where they were.
    pub enabled: bool,
    /// The step a widget snaps to when it is moved, in logical pixels (1 to
    /// 64; 1: none). It also lines up with the edges of the widgets beside it.
    #[serde(deserialize_with = "grid")]
    pub grid: u32,
    pub weather: WeatherConfig,
    /// The widgets, `[[widgets.item]]`.
    #[serde(rename = "item", skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<WidgetItem>,
}

impl Default for WidgetsConfig {
    fn default() -> Self {
        WidgetsConfig {
            enabled: true,
            grid: 8,
            weather: WeatherConfig::default(),
            items: Vec::new(),
        }
    }
}

impl WidgetsConfig {
    /// Every id once.
    pub(crate) fn validate(&self, source: &str) -> Result<(), (String, usize)> {
        for (i, item) in self.items.iter().enumerate() {
            if self.items[..i].iter().any(|o| o.id == item.id) {
                let quoted = format!("\"{}\"", item.id);
                let at = super::line_offsets(source, "id")
                    .into_iter()
                    .filter(|&o| source[o..].lines().next().is_some_and(|l| l.contains(&quoted)))
                    .nth(1)
                    .unwrap_or(0);
                return Err((
                    format!(
                        "widgets: two widgets are called \"{}\"; each id is one widget's",
                        item.id
                    ),
                    at,
                ));
            }
        }
        Ok(())
    }
}
