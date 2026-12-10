//! `[[rules]]` of `metator.toml`: what to do with a window when it opens,
//! chosen by its app id and title.

use std::fmt;
use std::str::FromStr;

use serde::de::{self, SeqAccess, Visitor};
use serde::ser::SerializeSeq;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::layout::LayoutKind;
use super::workspaces::SnapZone;

/// An app id or title pattern.
///
/// `/.../` (slashes around it) is a regular expression, matched anywhere in
/// the value unless anchored; anything else is a glob: `*` matches any run
/// of characters, `?` any one character, everything else itself, over the
/// whole value. A glob has no malformed form, so only a regular expression
/// can be rejected. This crate does not compile the expression (it has no
/// regex dependency): it checks the delimiters, that the expression is not
/// empty and that it does not end in a lone backslash; the program that
/// applies the rule compiles it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Pattern {
    Glob(String),
    /// The expression without its slashes.
    Regex(String),
}

impl Pattern {
    /// The pattern as written in the file (a regular expression with its slashes).
    pub fn source(&self) -> String {
        self.to_string()
    }
}

impl FromStr for Pattern {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        if s.len() >= 2 && s.starts_with('/') && s.ends_with('/') {
            let inner = &s[1..s.len() - 1];
            if inner.is_empty() {
                return Err(format!(
                    "the regular expression \"{s}\" is empty (write a glob such as \"*\" to match everything)"
                ));
            }
            let trailing = inner.bytes().rev().take_while(|b| *b == b'\\').count();
            if trailing % 2 == 1 {
                return Err(format!(
                    "the regular expression \"{s}\" ends in a lone backslash (the closing slash is not part of it)"
                ));
            }
            Ok(Pattern::Regex(inner.to_owned()))
        } else {
            Ok(Pattern::Glob(s.to_owned()))
        }
    }
}

impl fmt::Display for Pattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Pattern::Glob(g) => f.write_str(g),
            Pattern::Regex(r) => write!(f, "/{r}/"),
        }
    }
}

impl Serialize for Pattern {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Pattern {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?.parse().map_err(de::Error::custom)
    }
}

/// A window size in logical pixels, written `[width, height]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowSize {
    pub width: u32,
    pub height: u32,
}

impl Serialize for WindowSize {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut seq = s.serialize_seq(Some(2))?;
        seq.serialize_element(&self.width)?;
        seq.serialize_element(&self.height)?;
        seq.end()
    }
}

impl<'de> Deserialize<'de> for WindowSize {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = Vec::<i64>::deserialize(d)?;
        let bad = || {
            de::Error::custom(format!(
                "size must be two positive numbers, [width, height], found {v:?}"
            ))
        };
        match v[..] {
            [w, h] if (1..=i64::from(i32::MAX)).contains(&w) && (1..=i64::from(i32::MAX)).contains(&h) => {
                Ok(WindowSize {
                    width: w as u32,
                    height: h as u32,
                })
            }
            _ => Err(bad()),
        }
    }
}

/// Where a window opens: `"centre"` (or `"center"`) in the usable area of
/// its output, or `[x, y]` from that area's top-left corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RulePosition {
    Centre,
    At { x: i32, y: i32 },
}

impl Serialize for RulePosition {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            RulePosition::Centre => s.serialize_str("centre"),
            RulePosition::At { x, y } => {
                let mut seq = s.serialize_seq(Some(2))?;
                seq.serialize_element(x)?;
                seq.serialize_element(y)?;
                seq.end()
            }
        }
    }
}

impl<'de> Deserialize<'de> for RulePosition {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = RulePosition;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("\"centre\" or [x, y]")
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<RulePosition, E> {
                if v == "centre" || v == "center" {
                    Ok(RulePosition::Centre)
                } else {
                    Err(E::custom(format!("position \"{v}\": expected \"centre\" or [x, y]")))
                }
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<RulePosition, A::Error> {
                let mut next = |what: &str| -> Result<i32, A::Error> {
                    let v: i64 = seq.next_element()?.ok_or_else(|| {
                        de::Error::custom(format!("position needs two numbers, [x, y]; {what} is missing"))
                    })?;
                    i32::try_from(v).map_err(|_| de::Error::custom(format!("position {what} is out of range: {v}")))
                };
                let x = next("x")?;
                let y = next("y")?;
                if seq.next_element::<de::IgnoredAny>()?.is_some() {
                    return Err(de::Error::custom("position takes two numbers, [x, y]"));
                }
                Ok(RulePosition::At { x, y })
            }
        }
        d.deserialize_any(V)
    }
}

/// One entry of `[[rules]]`. A rule matches when every matcher it has
/// (`app_id`, `title`) matches; at least one is required. The other keys are
/// what to do with a matching window; unset ones leave the window alone.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Rule {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app_id: Option<Pattern>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<Pattern>,
    /// Float above the tiled layout in tiling mode.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub floating: Option<bool>,
    /// Size of the free geometry (used when floating or in stacking mode).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<WindowSize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<RulePosition>,
    /// The workspace on the output, counting from 1; past the last one the
    /// window goes to the empty workspace at the end.
    #[serde(deserialize_with = "opt_workspace", skip_serializing_if = "Option::is_none")]
    pub workspace: Option<u32>,
    /// The output, by connector name.
    #[serde(deserialize_with = "opt_output", skip_serializing_if = "Option::is_none")]
    pub output: Option<String>,
    /// Width of the window's column as a fraction of the usable width, 0.1 to 1.
    #[serde(deserialize_with = "opt_column_width", skip_serializing_if = "Option::is_none")]
    pub column_width: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fullscreen: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub maximized: Option<bool>,
    /// Whether the window takes focus when it opens.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub focus: Option<bool>,
    /// 0 (invisible) to 1 (opaque).
    #[serde(deserialize_with = "opt_opacity", skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f64>,
    /// The layout of the workspace the window opens on, when it is the first
    /// window there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layout: Option<LayoutKind>,
    /// Keep the window above the others.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub always_on_top: Option<bool>,
    /// Show the window on every workspace of its output.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub all_workspaces: Option<bool>,
    /// Open the window snapped to a zone of the usable area (its free
    /// geometry).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snap: Option<SnapZone>,
    /// Effects (`[effects]` for every window; these for the windows the
    /// rule matches): the opacity while another window has the focus,
    /// 0 to 1.
    #[serde(
        deserialize_with = "super::effects::opt_inactive_opacity",
        skip_serializing_if = "Option::is_none"
    )]
    pub inactive_opacity: Option<f64>,
    /// Blur behind the window: σ in logical pixels, 0 (none) to 64.
    #[serde(
        deserialize_with = "super::effects::opt_blur",
        skip_serializing_if = "Option::is_none"
    )]
    pub blur: Option<f64>,
    /// Corner radius, logical pixels, 0 (square) to 64.
    #[serde(
        deserialize_with = "super::effects::opt_corner",
        skip_serializing_if = "Option::is_none"
    )]
    pub corner: Option<f64>,
    /// A shadow (as `[effects]` draws it), or none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shadow: Option<bool>,
    /// Dimmed this much while another window has the focus, 0 to 1.
    #[serde(
        deserialize_with = "super::effects::opt_dim",
        skip_serializing_if = "Option::is_none"
    )]
    pub dim: Option<f64>,
    /// The window's colour: `{ color, amount, saturation, brightness }`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tint: Option<super::effects::RuleTint>,
    /// A window shader file (WGSL, `fn window_effect`); empty: none (also
    /// none of `[effects]`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shader: Option<String>,
    /// Its time runs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shader_animated: Option<bool>,
    /// Effects on a window that places itself (an X11 tooltip, menu or
    /// override-redirect window): none unless this is true.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub override_redirect: Option<bool>,
    /// Its content is never shown to plugins: a plugin's window thumbnail
    /// of it is a blank plate with the app's icon, and it is blanked before
    /// the screen's colours are sampled. Followed at every update (a
    /// title that changes changes it). The password, polkit and secret
    /// prompts and the portal's pickers are secret whatever a rule says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secret: Option<bool>,
}

/// The app ids of the password managers whose windows are secret by
/// default (the default `[[rules]]` of metator.toml, one each): a short
/// list of well-known ones, by the app id their own packages give their
/// windows. A metator.toml with `[[rules]]` of its own replaces the list
/// as a whole, as `[[bindings]]` do.
pub const SECRET_APPS: &[&str] = &[
    "org.keepassxc.KeePassXC",
    "Bitwarden",
    "com.bitwarden.desktop",
    "1Password",
    "org.gnome.World.Secrets",
    "org.gnome.seahorse.Application",
    "org.kde.kwalletmanager*",
];

/// The default `[[rules]]`: one per [`SECRET_APPS`], `secret = true`.
pub fn default_rules() -> Vec<Rule> {
    SECRET_APPS
        .iter()
        .map(|app| Rule {
            app_id: Some(Pattern::Glob((*app).to_owned())),
            secret: Some(true),
            ..Rule::default()
        })
        .collect()
}

fn opt_workspace<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u32>, D::Error> {
    super::workspace_number(d).map(Some)
}

fn opt_output<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    super::non_empty_opt(d, "output")
}

fn opt_column_width<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    super::ranged(d, "column_width", 0.1, 1.0).map(Some)
}

fn opt_opacity<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    super::ranged(d, "opacity", 0.0, 1.0).map(Some)
}
