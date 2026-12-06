//! `[effects]` in `metator.toml`: effects over every window (limen draws
//! them, metator decides them; `limen/docs/window-effects.md`), and the
//! effect keys of `[[rules]]` for one application.
//!
//! Everything is off by default: a window looks as its program draws it.
//! A window that covers its output (fullscreen) gets none unless
//! `fullscreen = true`; a window that places itself (an X11 tooltip or
//! override-redirect window) none unless a rule says `override_redirect =
//! true`.
//!
//! Colours that are not set follow `[theme.palette]` in `victi.toml`: the
//! blur's tint and the dim colour are the palette's `surface`, the shadow
//! black.

use serde::{Deserialize, Deserializer, Serialize};

use super::shared::Color;

/// The most a corner radius may be, logical pixels.
pub const MAX_CORNER: f64 = 64.0;
/// The most a blur's σ may be, logical pixels.
pub const MAX_BLUR: f64 = 64.0;
/// The most a shadow's radius may be, logical pixels.
pub const MAX_SHADOW: f64 = 128.0;

/// The `[effects]` table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EffectsConfig {
    /// The opacity of windows that do not have the focus, 0.1 to 1 (1:
    /// as opaque as the focused one).
    #[serde(deserialize_with = "inactive_opacity")]
    pub inactive_opacity: f64,
    /// Blur behind translucent windows: σ in logical pixels, 0 (off) to 64.
    #[serde(deserialize_with = "blur")]
    pub blur: f64,
    /// How much the blur is tinted with `blur_tint_color`, 0 to 1.
    #[serde(deserialize_with = "unit_blur_tint")]
    pub blur_tint: f64,
    /// The blur's tint; the palette's `surface` when not set.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blur_tint_color: Option<Color>,
    /// Rounded corners, logical pixels, 0 (square) to 64.
    #[serde(deserialize_with = "corner_radius")]
    pub corner_radius: f64,
    /// A shadow under every window.
    pub shadow: bool,
    /// Its blur radius, logical pixels, 0 to 128.
    #[serde(deserialize_with = "shadow_radius")]
    pub shadow_radius: f64,
    /// Its offset, logical pixels: [x, y].
    pub shadow_offset: [i32; 2],
    /// Its colour; black when not set.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shadow_color: Option<Color>,
    /// Its opacity, 0 to 1.
    #[serde(deserialize_with = "shadow_opacity")]
    pub shadow_opacity: f64,
    /// The focused window's shadow is this much larger (radius and
    /// opacity), 1 to 2.
    #[serde(deserialize_with = "shadow_active")]
    pub shadow_active: f64,
    /// Windows without the focus are dimmed this much, 0 (off) to 1.
    #[serde(deserialize_with = "inactive_dim")]
    pub inactive_dim: f64,
    /// Towards this colour; the palette's `surface` when not set.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dim_color: Option<Color>,
    /// Effects on fullscreen windows too (off: a fullscreen window is shown
    /// as it is, and may be scanned out directly).
    pub fullscreen: bool,
    /// A window shader (WGSL, `fn window_effect`) every window is drawn
    /// through; empty: none.
    pub shader: String,
    /// Its time runs (frames keep coming while a window using it is shown).
    pub shader_animated: bool,
}

impl Default for EffectsConfig {
    fn default() -> Self {
        EffectsConfig {
            inactive_opacity: 1.0,
            blur: 0.0,
            blur_tint: 0.0,
            blur_tint_color: None,
            corner_radius: 0.0,
            shadow: false,
            shadow_radius: 24.0,
            shadow_offset: [0, 6],
            shadow_color: None,
            shadow_opacity: 0.45,
            shadow_active: 1.25,
            inactive_dim: 0.0,
            dim_color: None,
            fullscreen: false,
            shader: String::new(),
            shader_animated: false,
        }
    }
}

impl EffectsConfig {
    /// Whether any effect is on (the defaults have none).
    pub fn any(&self) -> bool {
        self.inactive_opacity < 1.0
            || self.blur > 0.0
            || self.corner_radius > 0.0
            || self.shadow
            || self.inactive_dim > 0.0
            || !self.shader.is_empty()
    }
}

/// `tint` of a rule: the window's colour.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RuleTint {
    /// Mixed in by `amount`; the palette's `accent` when not set.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<Color>,
    /// 0 (none) to 1 (all of it).
    #[serde(deserialize_with = "unit_tint")]
    pub amount: f64,
    /// 0 (grey) to 4; 1 leaves it.
    #[serde(deserialize_with = "factor_saturation")]
    pub saturation: f64,
    /// 0 (black) to 4; 1 leaves it.
    #[serde(deserialize_with = "factor_brightness")]
    pub brightness: f64,
}

impl Default for RuleTint {
    fn default() -> Self {
        RuleTint {
            color: None,
            amount: 0.0,
            saturation: 1.0,
            brightness: 1.0,
        }
    }
}

fn inactive_opacity<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    super::ranged(d, "inactive_opacity", 0.1, 1.0)
}
fn blur<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    super::ranged(d, "blur", 0.0, MAX_BLUR)
}
fn unit_blur_tint<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    super::ranged(d, "blur_tint", 0.0, 1.0)
}
fn corner_radius<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    super::ranged(d, "corner_radius", 0.0, MAX_CORNER)
}
fn shadow_radius<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    super::ranged(d, "shadow_radius", 0.0, MAX_SHADOW)
}
fn shadow_opacity<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    super::ranged(d, "shadow_opacity", 0.0, 1.0)
}
fn shadow_active<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    super::ranged(d, "shadow_active", 1.0, 2.0)
}
fn inactive_dim<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    super::ranged(d, "inactive_dim", 0.0, 1.0)
}
fn unit_tint<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    super::ranged(d, "tint.amount", 0.0, 1.0)
}
fn factor_saturation<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    super::ranged(d, "tint.saturation", 0.0, 4.0)
}
fn factor_brightness<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    super::ranged(d, "tint.brightness", 0.0, 4.0)
}

pub(crate) fn opt_inactive_opacity<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    super::ranged(d, "inactive_opacity", 0.0, 1.0).map(Some)
}
pub(crate) fn opt_blur<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    super::ranged(d, "blur", 0.0, MAX_BLUR).map(Some)
}
pub(crate) fn opt_corner<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    super::ranged(d, "corner", 0.0, MAX_CORNER).map(Some)
}
pub(crate) fn opt_dim<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    super::ranged(d, "dim", 0.0, 1.0).map(Some)
}
