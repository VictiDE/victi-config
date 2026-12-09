//! `limen.toml`: the compositor's input devices, outputs, cursor, motion,
//! renderer and Xwayland.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

use super::shared::Appearance;

// ---------------------------------------------------------------- input ---

/// How the pointer speeds up with the speed of the hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AccelProfile {
    #[default]
    Adaptive,
    Flat,
}

/// How a touchpad turns a click into a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClickMethod {
    /// Buttons are the bottom corners of the pad.
    #[default]
    ButtonAreas,
    /// The number of fingers down chooses the button.
    Clickfinger,
}

/// How a touchpad scrolls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScrollMethod {
    #[default]
    TwoFinger,
    Edge,
}

fn repeat_delay<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    super::ranged_int(d, "repeat_delay", 100, 5000)
}

fn repeat_rate<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    super::ranged_int(d, "repeat_rate", 1, 200)
}

fn layout<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let v = super::non_empty(d, "layout")?;
    xkb_names(&v, "layout").map(|()| v).map_err(de::Error::custom)
}

fn xkb_name<'de, D: Deserializer<'de>>(what: &'static str) -> impl Fn(D) -> Result<String, D::Error> {
    move |d| {
        let v = String::deserialize(d)?;
        xkb_names(&v, what).map(|()| v).map_err(de::Error::custom)
    }
}

fn variant<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    xkb_name("variant")(d)
}

fn options<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    xkb_name("options")(d)
}

fn kb_model<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    xkb_name("model")(d)
}

/// xkb names are comma-separated lists of words without spaces or control characters.
fn xkb_names(v: &str, what: &str) -> Result<(), String> {
    match v.chars().find(|c| c.is_whitespace() || c.is_control()) {
        Some(c) => Err(format!("{what} must not contain {c:?}, found \"{v}\"")),
        None => Ok(()),
    }
}

/// The `[input.keyboard]` table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct KeyboardConfig {
    /// xkb layout, or a comma-separated list of layouts (`"us,de"`).
    #[serde(deserialize_with = "layout")]
    pub layout: String,
    /// xkb variant; empty is the layout's own.
    #[serde(deserialize_with = "variant")]
    pub variant: String,
    /// xkb options (`"ctrl:nocaps,compose:ralt"`); empty is none.
    #[serde(deserialize_with = "options")]
    pub options: String,
    /// xkb model; empty is the default model.
    #[serde(deserialize_with = "kb_model")]
    pub model: String,
    /// Milliseconds a key is held before it repeats, 100 to 5000.
    #[serde(deserialize_with = "repeat_delay")]
    pub repeat_delay: u32,
    /// Repeats per second, 1 to 200.
    #[serde(deserialize_with = "repeat_rate")]
    pub repeat_rate: u32,
    /// Num Lock is on at start.
    pub numlock: bool,
}

impl Default for KeyboardConfig {
    fn default() -> Self {
        KeyboardConfig {
            layout: "us".to_owned(),
            variant: String::new(),
            options: String::new(),
            model: String::new(),
            repeat_delay: 600,
            repeat_rate: 25,
            numlock: false,
        }
    }
}

fn accel_speed<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    super::ranged(d, "accel_speed", -1.0, 1.0)
}

fn scroll_factor<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    super::ranged(d, "scroll_factor", 0.1, 10.0)
}

/// The `[input.pointer]` table (mice and trackballs).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PointerConfig {
    /// -1.0 (slowest) to 1.0 (fastest).
    #[serde(deserialize_with = "accel_speed")]
    pub accel_speed: f64,
    pub accel_profile: AccelProfile,
    pub natural_scroll: bool,
    pub left_handed: bool,
    /// Multiplier on scroll distance, 0.1 to 10.
    #[serde(deserialize_with = "scroll_factor")]
    pub scroll_factor: f64,
}

impl Default for PointerConfig {
    fn default() -> Self {
        PointerConfig {
            accel_speed: 0.0,
            accel_profile: AccelProfile::Adaptive,
            natural_scroll: false,
            left_handed: false,
            scroll_factor: 1.0,
        }
    }
}

/// The `[input.touchpad]` table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TouchpadConfig {
    /// -1.0 (slowest) to 1.0 (fastest).
    #[serde(deserialize_with = "accel_speed")]
    pub accel_speed: f64,
    pub accel_profile: AccelProfile,
    pub natural_scroll: bool,
    pub left_handed: bool,
    /// Multiplier on scroll distance, 0.1 to 10.
    #[serde(deserialize_with = "scroll_factor")]
    pub scroll_factor: f64,
    /// Tapping clicks.
    pub tap: bool,
    /// Tap, then tap again and drag.
    pub tap_drag: bool,
    /// Ignore the pad while keys are typed.
    pub disable_while_typing: bool,
    pub click_method: ClickMethod,
    pub scroll_method: ScrollMethod,
}

impl Default for TouchpadConfig {
    fn default() -> Self {
        TouchpadConfig {
            accel_speed: 0.0,
            accel_profile: AccelProfile::Adaptive,
            natural_scroll: true,
            left_handed: false,
            scroll_factor: 1.0,
            tap: true,
            tap_drag: true,
            disable_while_typing: true,
            click_method: ClickMethod::ButtonAreas,
            scroll_method: ScrollMethod::TwoFinger,
        }
    }
}

/// The `[input]` table.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct InputConfig {
    pub keyboard: KeyboardConfig,
    pub pointer: PointerConfig,
    pub touchpad: TouchpadConfig,
}

// --------------------------------------------------------------- output ---

/// A display mode, written `"2560x1440@144"`; the refresh rate is optional
/// (without it the compositor takes the best rate of that size).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OutputMode {
    pub width: u32,
    pub height: u32,
    /// Hertz, up to 1000; fractional rates like 59.94 are allowed.
    pub refresh: Option<f64>,
}

impl FromStr for OutputMode {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        let bad = || format!("expected a mode like \"2560x1440@144\", found \"{s}\"");
        let digits = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
        let (size, refresh) = match s.split_once('@') {
            Some((size, r)) => (size, Some(r)),
            None => (s, None),
        };
        let (w, h) = size.split_once('x').ok_or_else(bad)?;
        if !digits(w) || !digits(h) {
            return Err(bad());
        }
        let dim = |t: &str, what: &str| {
            t.parse::<u32>()
                .ok()
                .filter(|n| (1..=65535).contains(n))
                .ok_or_else(|| format!("mode {what} must be between 1 and 65535, found {t}"))
        };
        let refresh = match refresh {
            None => None,
            Some(r) => {
                let plain = !r.is_empty()
                    && r.bytes().all(|b| b.is_ascii_digit() || b == b'.')
                    && r.bytes().filter(|&b| b == b'.').count() <= 1;
                let hz = r.parse::<f64>().ok().filter(|_| plain).ok_or_else(bad)?;
                if !(hz > 0.0 && hz <= 1000.0) {
                    return Err(format!("mode refresh rate must be above 0 and at most 1000, found {r}"));
                }
                Some(hz)
            }
        };
        Ok(OutputMode {
            width: dim(w, "width")?,
            height: dim(h, "height")?,
            refresh,
        })
    }
}

impl fmt::Display for OutputMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}x{}", self.width, self.height)?;
        if let Some(hz) = self.refresh {
            write!(f, "@{hz}")?;
        }
        Ok(())
    }
}

impl Serialize for OutputMode {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for OutputMode {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?.parse().map_err(de::Error::custom)
    }
}

/// Where an output's top-left corner sits in the global layout, in logical pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Position {
    pub x: i32,
    pub y: i32,
}

/// Rotation and mirroring of an output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Transform {
    #[default]
    Normal,
    Rotate90,
    Rotate180,
    Rotate270,
    Flipped,
    Flipped90,
    Flipped180,
    Flipped270,
}

impl Transform {
    const NAMES: [(&'static str, Transform); 8] = [
        ("normal", Transform::Normal),
        ("90", Transform::Rotate90),
        ("180", Transform::Rotate180),
        ("270", Transform::Rotate270),
        ("flipped", Transform::Flipped),
        ("flipped-90", Transform::Flipped90),
        ("flipped-180", Transform::Flipped180),
        ("flipped-270", Transform::Flipped270),
    ];

    /// The name used in the file.
    pub fn name(self) -> &'static str {
        Self::NAMES
            .iter()
            .find(|(_, t)| *t == self)
            .map_or("normal", |(n, _)| n)
    }
}

impl FromStr for Transform {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        Self::NAMES
            .iter()
            .find(|(n, _)| *n == s)
            .map(|(_, t)| *t)
            .ok_or_else(|| {
                let names: Vec<&str> = Self::NAMES.iter().map(|(n, _)| *n).collect();
                format!("unknown transform \"{s}\" (expected one of: {})", names.join(", "))
            })
    }
}

impl Serialize for Transform {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.name())
    }
}

impl<'de> Deserialize<'de> for Transform {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl de::Visitor<'_> for V {
            type Value = Transform;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a transform name")
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Transform, E> {
                v.parse().map_err(E::custom)
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Transform, E> {
                Err(E::custom(format!(
                    "a transform is written as a string: transform = \"{v}\""
                )))
            }
        }
        d.deserialize_any(V)
    }
}

/// Variable refresh rate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Vrr {
    #[default]
    Off,
    On,
    /// Only while a window is fullscreen.
    Fullscreen,
}

fn scale<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    super::ranged(d, "scale", 0.5, 4.0)
}

fn name<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    super::non_empty_opt(d, "name")
}

fn make<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    super::non_empty_opt(d, "make")
}

fn model<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    super::non_empty_opt(d, "model")
}

fn serial<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    super::non_empty_opt(d, "serial")
}

/// One `[[output]]` entry. `name`, `make`, `model` and `serial` choose the
/// outputs it applies to (every one given must match); at least one is needed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OutputConfig {
    /// Connector name, like `DP-1` or `eDP-1`.
    #[serde(deserialize_with = "name", skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(deserialize_with = "make", skip_serializing_if = "Option::is_none")]
    pub make: Option<String>,
    #[serde(deserialize_with = "model", skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(deserialize_with = "serial", skip_serializing_if = "Option::is_none")]
    pub serial: Option<String>,
    /// Without it, the output's preferred mode.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<OutputMode>,
    /// Fractional scale, 0.5 to 4.
    #[serde(deserialize_with = "scale")]
    pub scale: f64,
    /// Without it, the compositor places the output after the others.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<Position>,
    pub transform: Transform,
    pub vrr: Vrr,
    /// `false` turns the output off.
    pub enabled: bool,
    /// The main monitor: where things go that belong to no monitor yet.
    /// At most one entry may set it; without one, the monitor at the
    /// layout's origin is the main one.
    pub primary: bool,
}

impl Default for OutputConfig {
    fn default() -> Self {
        OutputConfig {
            name: None,
            make: None,
            model: None,
            serial: None,
            mode: None,
            scale: 1.0,
            position: None,
            transform: Transform::Normal,
            vrr: Vrr::Off,
            enabled: true,
            primary: false,
        }
    }
}

impl OutputConfig {
    /// Whether this entry applies to the output with these properties. An
    /// unknown make, model or serial is the empty string and matches nothing.
    pub fn matches(&self, name: &str, make: &str, model: &str, serial: &str) -> bool {
        let is = |want: &Option<String>, got: &str| want.as_deref().is_none_or(|w| w == got);
        is(&self.name, name) && is(&self.make, make) && is(&self.model, model) && is(&self.serial, serial)
    }

    fn selector(&self) -> (&Option<String>, &Option<String>, &Option<String>, &Option<String>) {
        (&self.name, &self.make, &self.model, &self.serial)
    }
}

// ----------------------------------------------------- cursor and motion ---

fn cursor_theme<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    super::non_empty(d, "theme")
}

fn cursor_size<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    super::ranged_int(d, "size", 8, 256)
}

/// The `[cursor]` table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CursorConfig {
    /// An xcursor theme name.
    #[serde(deserialize_with = "cursor_theme")]
    pub theme: String,
    /// Logical pixels, 8 to 256.
    #[serde(deserialize_with = "cursor_size")]
    pub size: u32,
}

impl Default for CursorConfig {
    fn default() -> Self {
        CursorConfig {
            theme: "default".to_owned(),
            size: 24,
        }
    }
}

fn stiffness<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    super::ranged(d, "spring_stiffness", 10.0, 10000.0)
}

fn damping<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    super::ranged(d, "damping_ratio", 0.1, 5.0)
}

/// The `[motion]` table: the springs that animate windows and layers.
///
/// `reduced_motion` in `victi.toml` wins over this table: see [`MotionConfig::resolve`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MotionConfig {
    /// `false` makes every change instant.
    pub enabled: bool,
    /// Spring stiffness, 10 to 10000. 800 is the compositor's own value.
    #[serde(deserialize_with = "stiffness")]
    pub spring_stiffness: f64,
    /// 1.0 settles without overshoot; below that it bounces. 0.1 to 5.
    #[serde(deserialize_with = "damping")]
    pub damping_ratio: f64,
    /// How the windows of one workspace give way to another's when the
    /// shown workspace of an output changes (the window manager draws it,
    /// with the spring above).
    pub workspace: WorkspaceMotion,
    /// `[motion.shaders]`: windows opening, closing and resizing drawn
    /// through shaders the user writes.
    pub shaders: ShadersConfig,
    /// `[motion.effects]`: per hook, the look's effect or limen's own
    /// (`crate::fx::Choices`).
    pub effects: crate::fx::Choices,
    /// The effects of the look (and plugins) in use: the plan the shell
    /// wrote (`crate::fx::Plan`), an absolute path. Written by the shell
    /// when it applies a look.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub look_effects: Option<String>,
}

impl Default for MotionConfig {
    fn default() -> Self {
        MotionConfig {
            enabled: true,
            spring_stiffness: 800.0,
            damping_ratio: 1.0,
            workspace: WorkspaceMotion::default(),
            shaders: ShadersConfig::default(),
            effects: Default::default(),
            look_effects: None,
        }
    }
}

/// `[motion] workspace`: the transition between two workspaces of one
/// output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WorkspaceMotion {
    /// The outgoing workspace's windows move out and the incoming one's in,
    /// vertically, in the direction of the switch (the list of workspaces
    /// runs from top to bottom).
    #[default]
    Slide,
    /// The outgoing windows fade out while the incoming ones fade in.
    Fade,
    /// At once.
    None,
    /// The look's switch effect (limen draws it through the look's
    /// shader, `[effects.workspace]`); the slide when it has none.
    Look,
}

impl WorkspaceMotion {
    /// As written in the file.
    pub fn name(self) -> &'static str {
        match self {
            WorkspaceMotion::Slide => "slide",
            WorkspaceMotion::Fade => "fade",
            WorkspaceMotion::None => "none",
            WorkspaceMotion::Look => "look",
        }
    }

    /// The transition to draw given the switches that turn motion off:
    /// `[motion] enabled = false` or `reduced_motion` in `victi.toml`
    /// make it `None`.
    pub fn resolve(self, motion: &MotionConfig, appearance: &Appearance) -> WorkspaceMotion {
        if motion.enabled && !appearance.reduced_motion {
            self
        } else {
            WorkspaceMotion::None
        }
    }
}

impl MotionConfig {
    /// The motion to use given the shared accessibility setting: with
    /// `appearance.reduced_motion` on, animation is off whatever `enabled` says.
    /// Off, the compositor uses no animation shader either.
    pub fn resolve(&self, appearance: &Appearance) -> MotionConfig {
        MotionConfig {
            enabled: self.enabled && !appearance.reduced_motion,
            ..self.clone()
        }
    }
}

/// How the progress of an animation shader's animation runs from 0 to 1:
/// a CSS cubic Bézier (by name or as `[x1, y1, x2, y2]`), or `"spring"`, the
/// `[motion]` spring.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Curve {
    Linear,
    Ease,
    EaseIn,
    EaseOut,
    EaseInOut,
    /// `x1` and `x2` within 0 to 1; `y1` and `y2` within -2 to 3 (a curve
    /// that overshoots).
    Bezier([f64; 4]),
    /// `[motion]`'s spring from 0 to 1: the duration is the spring's.
    Spring,
}

impl Curve {
    const NAMES: [(&'static str, Curve); 6] = [
        ("linear", Curve::Linear),
        ("ease", Curve::Ease),
        ("ease-in", Curve::EaseIn),
        ("ease-out", Curve::EaseOut),
        ("ease-in-out", Curve::EaseInOut),
        ("spring", Curve::Spring),
    ];

    /// The control points of a Bézier curve (CSS's values for the names);
    /// `None` for the spring.
    pub fn bezier(&self) -> Option<[f64; 4]> {
        match self {
            Curve::Linear => Some([0.0, 0.0, 1.0, 1.0]),
            Curve::Ease => Some([0.25, 0.1, 0.25, 1.0]),
            Curve::EaseIn => Some([0.42, 0.0, 1.0, 1.0]),
            Curve::EaseOut => Some([0.0, 0.0, 0.58, 1.0]),
            Curve::EaseInOut => Some([0.42, 0.0, 0.58, 1.0]),
            Curve::Bezier(points) => Some(*points),
            Curve::Spring => None,
        }
    }

    fn name(&self) -> Option<&'static str> {
        Self::NAMES.iter().find(|(_, c)| c == self).map(|(n, _)| *n)
    }
}

impl Serialize for Curve {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match (self.name(), self) {
            (Some(name), _) => s.serialize_str(name),
            (None, Curve::Bezier(points)) => points.serialize(s),
            (None, _) => unreachable!("every curve but a Bézier has a name"),
        }
    }
}

impl<'de> Deserialize<'de> for Curve {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> de::Visitor<'de> for V {
            type Value = Curve;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a curve: \"linear\", \"ease\", \"ease-in\", \"ease-out\", \"ease-in-out\", \"spring\" or [x1, y1, x2, y2]")
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Curve, E> {
                Curve::NAMES
                    .iter()
                    .find(|(n, _)| *n == v)
                    .map(|(_, c)| *c)
                    .ok_or_else(|| {
                        E::custom(format!(
                            "unknown curve {v:?}: {}",
                            Curve::NAMES.map(|(n, _)| n).join(", ")
                        ))
                    })
            }
            fn visit_seq<A: de::SeqAccess<'de>>(self, mut seq: A) -> Result<Curve, A::Error> {
                let mut points = Vec::with_capacity(4);
                while let Some(v) = seq.next_element::<f64>()? {
                    points.push(v);
                }
                let [x1, y1, x2, y2] = points[..] else {
                    return Err(de::Error::custom(format!(
                        "a cubic Bézier curve has four numbers [x1, y1, x2, y2], found {}",
                        points.len()
                    )));
                };
                if !points.iter().all(|v| v.is_finite()) {
                    return Err(de::Error::custom("a curve's numbers must be finite"));
                }
                if !(0.0..=1.0).contains(&x1) || !(0.0..=1.0).contains(&x2) {
                    return Err(de::Error::custom(format!(
                        "a curve's x1 and x2 must be between 0 and 1, found {x1} and {x2}"
                    )));
                }
                if !(-2.0..=3.0).contains(&y1) || !(-2.0..=3.0).contains(&y2) {
                    return Err(de::Error::custom(format!(
                        "a curve's y1 and y2 must be between -2 and 3, found {y1} and {y2}"
                    )));
                }
                Ok(Curve::Bezier([x1, y1, x2, y2]))
            }
        }
        d.deserialize_any(V)
    }
}

fn shader<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    let v = String::deserialize(d)?;
    if v.trim().is_empty() {
        return Err(de::Error::custom(
            "a shader is a file name or WGSL source, not empty (leave the key out for none)",
        ));
    }
    if v.len() > ShadersConfig::MAX_SOURCE {
        return Err(de::Error::custom(format!(
            "an inline shader is at most {} bytes, found {}",
            ShadersConfig::MAX_SOURCE,
            v.len()
        )));
    }
    Ok(Some(v))
}

fn shader_duration<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    super::ranged_int(d, "a shader animation's duration (ms)", 50, 5000)
}

/// Where an animation shader comes from: [`ShadersConfig::source`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShaderSource {
    /// WGSL written in the file itself.
    Inline(String),
    /// A file of WGSL.
    File(std::path::PathBuf),
}

/// The `[motion.shaders]` table: windows opening, closing and resizing
/// drawn through a WGSL function the user writes (the compositor's
/// `docs/animation-shaders.md` has the interface). Each shader is optional;
/// without one, that animation is the compositor's own.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ShadersConfig {
    /// `fn open_color(coords: vec2<f32>, anim: WindowAnim) -> vec4<f32>`: a
    /// file (relative to the settings folder, `~/...` or absolute) or the
    /// WGSL itself (a value with a newline or a `{`).
    #[serde(deserialize_with = "shader", skip_serializing_if = "Option::is_none")]
    pub open: Option<String>,
    /// `fn close_color(...)`, as `open`.
    #[serde(deserialize_with = "shader", skip_serializing_if = "Option::is_none")]
    pub close: Option<String>,
    /// `fn resize_color(...)`, as `open`. A resize follows the window's
    /// spring: it has no duration of its own.
    #[serde(deserialize_with = "shader", skip_serializing_if = "Option::is_none")]
    pub resize: Option<String>,
    /// How long a window takes to open, in milliseconds (50 to 5000).
    #[serde(deserialize_with = "shader_duration")]
    pub open_duration: u32,
    /// How long a window takes to close, in milliseconds (50 to 5000).
    #[serde(deserialize_with = "shader_duration")]
    pub close_duration: u32,
    pub open_curve: Curve,
    pub close_curve: Curve,
}

impl Default for ShadersConfig {
    fn default() -> Self {
        ShadersConfig {
            open: None,
            close: None,
            resize: None,
            open_duration: 250,
            close_duration: 200,
            open_curve: Curve::EaseOut,
            close_curve: Curve::EaseOut,
        }
    }
}

impl ShadersConfig {
    /// The largest shader, inline or in a file, in bytes.
    pub const MAX_SOURCE: usize = 64 * 1024;

    /// What a shader value names: WGSL when it has a newline or a `{`, else
    /// a file, relative to `dir` (the settings folder) unless it is
    /// absolute or starts with `~/` (the home folder, from `$HOME`).
    pub fn source(value: &str, dir: &std::path::Path) -> ShaderSource {
        if value.contains('\n') || value.contains('{') {
            return ShaderSource::Inline(value.to_owned());
        }
        let value = value.trim();
        if let Some(rest) = value.strip_prefix("~/")
            && let Some(home) = std::env::var_os("HOME").filter(|h| !h.is_empty())
        {
            return ShaderSource::File(std::path::PathBuf::from(home).join(rest));
        }
        ShaderSource::File(dir.join(value))
    }
}

// -------------------------------------------------- render and xwayland ---

fn gpu<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    super::non_empty_opt(d, "gpu")
}

fn blur_radius<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u32>, D::Error> {
    super::ranged_int(d, "max_blur_radius", 1, 256).map(Some)
}

/// The `[render]` table.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RenderConfig {
    /// Part of the name of the GPU adapter to use, or `"software"` for the
    /// software renderer. Without it, the compositor picks.
    #[serde(deserialize_with = "gpu", skip_serializing_if = "Option::is_none")]
    pub gpu: Option<String>,
    /// Upper limit for the blur radius of any material, 1 to 256 logical
    /// pixels. Without it, no limit.
    #[serde(deserialize_with = "blur_radius", skip_serializing_if = "Option::is_none")]
    pub max_blur_radius: Option<u32>,
}

impl RenderConfig {
    /// `gpu = "software"`.
    pub fn software(&self) -> bool {
        self.gpu.as_deref() == Some("software")
    }
}

fn xwayland_command<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    super::non_empty(d, "command")
}

/// The `[xwayland]` table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct XwaylandConfig {
    pub enabled: bool,
    /// The program that serves X11 clients.
    #[serde(deserialize_with = "xwayland_command")]
    pub command: String,
}

impl Default for XwaylandConfig {
    fn default() -> Self {
        XwaylandConfig {
            enabled: true,
            command: "xwayland-satellite".to_owned(),
        }
    }
}

// ---------------------------------------------------------------- whole ---

/// The whole of `limen.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LimenConfig {
    #[serde(deserialize_with = "super::version")]
    pub version: u32,
    pub input: InputConfig,
    /// The `[[output]]` entries, in file order; the first that matches wins.
    #[serde(rename = "output")]
    pub outputs: Vec<OutputConfig>,
    pub cursor: CursorConfig,
    pub motion: MotionConfig,
    pub render: RenderConfig,
    pub xwayland: XwaylandConfig,
}

impl Default for LimenConfig {
    fn default() -> Self {
        LimenConfig {
            version: super::default_version(),
            input: InputConfig::default(),
            outputs: Vec::new(),
            cursor: CursorConfig::default(),
            motion: MotionConfig::default(),
            render: RenderConfig::default(),
            xwayland: XwaylandConfig::default(),
        }
    }
}

impl LimenConfig {
    /// The first `[[output]]` entry that applies to an output with these
    /// properties (see [`OutputConfig::matches`]).
    pub fn output_for(&self, name: &str, make: &str, model: &str, serial: &str) -> Option<&OutputConfig> {
        self.outputs.iter().find(|o| o.matches(name, make, model, serial))
    }

    /// The `[[output]]` entry that says it is the main monitor, if any.
    pub fn primary_output(&self) -> Option<&OutputConfig> {
        self.outputs.iter().find(|o| o.primary)
    }

    /// Checks that cannot be expressed per field. Returns the message and the
    /// byte offset in `source` to report it at.
    pub(crate) fn validate(&self, source: &str) -> Result<(), (String, usize)> {
        let headers = super::line_offsets(source, "[[output]]");
        let at = |i: usize| headers.get(i).copied().unwrap_or(0);
        for (i, o) in self.outputs.iter().enumerate() {
            if o.selector() == (&None, &None, &None, &None) {
                return Err((
                    "an [[output]] needs at least one of name, make, model or serial".to_owned(),
                    at(i),
                ));
            }
            if self.outputs[..i].iter().any(|p| p.selector() == o.selector()) {
                return Err((
                    "this [[output]] selects the same outputs as an earlier one".to_owned(),
                    at(i),
                ));
            }
        }
        if let Some(first) = self.outputs.iter().position(|o| o.primary)
            && let Some(second) = self.outputs[first + 1..].iter().position(|o| o.primary)
        {
            return Err((
                format!(
                    "only one [[output]] can be primary, and the one at line {} is already",
                    source[..at(first)].matches('\n').count() + 1
                ),
                at(first + 1 + second),
            ));
        }
        Ok(())
    }
}
