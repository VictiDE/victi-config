//! `[overview]` of `metator.toml`: the overview (`toggle-overview`, Super+Tab
//! by default), in which every workspace of each monitor is drawn zoomed out,
//! stacked from top to bottom, over the monitor's wallpaper.
//!
//! ```toml
//! [overview]
//! zoom = 0.5               # a workspace's size in it, a part of the monitor's
//! wallpaper = true         # the wallpaper behind the workspaces (false: a plain fill)
//! backdrop = "look"        # its dim and blur: the look's, or "own" (below)
//! backdrop_dim = 30        # with "own": how much darker, in percent
//! backdrop_blur = 16       # with "own": how soft, in pixels
//! hot_corner = "top-left"  # the corner that opens it, or "none"
//! gesture_fingers = "four" # the touchpad swipe up that opens it: "three", "four" or "off"
//! ```
//!
//! How it behaves is metator's `docs/architecture.md`, "The overview".

use serde::{Deserialize, Deserializer, Serialize};

use super::shell::Corner;

/// The default of `zoom`.
pub const DEFAULT_ZOOM: f64 = 0.5;
/// The smallest and the largest `zoom`.
pub const MIN_ZOOM: f64 = 0.2;
pub const MAX_ZOOM: f64 = 0.8;
/// The largest `backdrop_dim`, in percent.
pub const MAX_DIM: u32 = 90;
/// The largest `backdrop_blur`, in logical pixels (limen's glass blurs up to
/// a sigma of 64).
pub const MAX_BLUR: u32 = 64;

/// Where the backdrop's dim and blur come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BackdropSource {
    /// The applied look's (its `ov_backdrop_dim` and `ov_backdrop_blur`).
    #[default]
    Look,
    /// `backdrop_dim` and `backdrop_blur` of this table.
    Own,
}

/// The corner of every monitor that opens the overview.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OverviewCorner {
    None,
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl OverviewCorner {
    /// The corner, if one is chosen.
    pub fn corner(self) -> Option<Corner> {
        match self {
            OverviewCorner::None => None,
            OverviewCorner::TopLeft => Some(Corner::TopLeft),
            OverviewCorner::TopRight => Some(Corner::TopRight),
            OverviewCorner::BottomLeft => Some(Corner::BottomLeft),
            OverviewCorner::BottomRight => Some(Corner::BottomRight),
        }
    }
}

/// The touchpad swipe up that opens the overview (and down, which closes it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OverviewFingers {
    /// Three fingers: a vertical three-finger swipe then opens and closes
    /// the overview instead of switching workspaces.
    Three,
    #[default]
    Four,
    /// No swipe opens it.
    Off,
}

impl OverviewFingers {
    /// How many fingers, if any.
    pub fn count(self) -> Option<u32> {
        match self {
            OverviewFingers::Three => Some(3),
            OverviewFingers::Four => Some(4),
            OverviewFingers::Off => None,
        }
    }
}

/// The `[overview]` table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OverviewConfig {
    /// How large a workspace is drawn, as a part of its monitor (0.2 to 0.8).
    #[serde(deserialize_with = "zoom")]
    pub zoom: f64,
    /// The monitor's wallpaper behind the workspaces; off, a plain fill of
    /// the theme's background.
    pub wallpaper: bool,
    /// Whose dim and blur the wallpaper behind is drawn with.
    pub backdrop: BackdropSource,
    /// With `backdrop = "own"`: how much the wallpaper behind is darkened,
    /// in percent (0 to 90; 0 leaves it as it is).
    #[serde(deserialize_with = "dim")]
    pub backdrop_dim: u32,
    /// With `backdrop = "own"`: how much it is blurred, in logical pixels
    /// (0 to 64; 0 leaves it sharp).
    #[serde(deserialize_with = "blur")]
    pub backdrop_blur: u32,
    /// The corner of every monitor whose dwell opens (and closes) the
    /// overview, as an entry of `[hot_corners]` would; an entry of
    /// `[[hot_corners.corner]]` for the same corner takes its place.
    pub hot_corner: OverviewCorner,
    /// The touchpad swipe up that opens it.
    pub gesture_fingers: OverviewFingers,
}

impl Default for OverviewConfig {
    fn default() -> Self {
        OverviewConfig {
            zoom: DEFAULT_ZOOM,
            wallpaper: true,
            backdrop: BackdropSource::Look,
            backdrop_dim: 30,
            backdrop_blur: 16,
            hot_corner: OverviewCorner::TopLeft,
            gesture_fingers: OverviewFingers::Four,
        }
    }
}

impl OverviewConfig {
    /// The dim and blur this table sets for the backdrop (percent, pixels),
    /// or `None` when the look's are used.
    pub fn own_backdrop(&self) -> Option<(u32, u32)> {
        (self.backdrop == BackdropSource::Own).then_some((self.backdrop_dim, self.backdrop_blur))
    }
}

fn zoom<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    super::ranged(d, "zoom", MIN_ZOOM, MAX_ZOOM)
}

fn dim<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    super::ranged_int(d, "backdrop_dim", 0, MAX_DIM)
}

fn blur<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    super::ranged_int(d, "backdrop_blur", 0, MAX_BLUR)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Result<OverviewConfig, String> {
        toml::from_str::<OverviewConfig>(text).map_err(|e| e.to_string())
    }

    #[test]
    fn defaults_are_niri_s_zoom_the_look_s_backdrop_and_the_top_left_corner() {
        let c = read("").unwrap();
        assert_eq!(c, OverviewConfig::default());
        assert_eq!(c.zoom, 0.5);
        assert!(c.wallpaper);
        assert_eq!(c.own_backdrop(), None);
        assert_eq!(c.hot_corner.corner(), Some(Corner::TopLeft));
        assert_eq!(c.gesture_fingers.count(), Some(4));
    }

    #[test]
    fn every_key_is_read() {
        let c = read(
            "zoom = 0.35\nwallpaper = false\nbackdrop = \"own\"\nbackdrop_dim = 0\nbackdrop_blur = 0\nhot_corner = \"none\"\ngesture_fingers = \"three\"\n",
        )
        .unwrap();
        assert_eq!(c.zoom, 0.35);
        assert!(!c.wallpaper);
        assert_eq!(c.own_backdrop(), Some((0, 0)));
        assert_eq!(c.hot_corner.corner(), None);
        assert_eq!(c.gesture_fingers.count(), Some(3));
        assert_eq!(read("gesture_fingers = \"off\"").unwrap().gesture_fingers.count(), None);
    }

    #[test]
    fn values_out_of_range_are_refused() {
        assert!(read("zoom = 0.1").unwrap_err().contains("zoom must be between"));
        assert!(read("zoom = 1.0").is_err());
        assert!(read("backdrop_dim = 95").is_err());
        assert!(read("backdrop_blur = 65").is_err());
        assert!(read("hot_corner = \"middle\"").is_err());
        assert!(read("gesture_fingers = 4").is_err());
        assert!(read("colour = 1").is_err());
    }
}
