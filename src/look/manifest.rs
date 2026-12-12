//! `look.toml`: what a look is (victi-session's docs/looks.md, §1).

use std::collections::BTreeMap;

use serde::Deserialize;

use super::version::{Level, Range, Version};
use crate::schema::limen::Curve;

/// The shell parts a `parts` look may replace (the supervisor's names).
pub const REPLACEABLE: [&str; 11] = [
    "bar",
    "dock",
    "launcher",
    "notifications",
    "osd",
    "session",
    "widgets",
    "player",
    "wallpaper",
    "clipboard",
    "screenshot",
];

/// What no look ever replaces, with why (said in the refusal).
pub const NEVER: [(&str, &str); 7] = [
    ("lock", "the lock holds the session's security"),
    ("greeter", "the login screen holds the system's security"),
    ("polkit", "the polkit dialog asks for administrator passwords"),
    ("netagent", "the network and Bluetooth dialog handles secrets"),
    ("portal", "the portal's pickers decide what applications may see"),
    ("pickers", "the portal's pickers decide what applications may see"),
    (
        "welcome",
        "the welcome tour changes settings and must stay VictiDE's own",
    ),
];

/// Services no part or shell of a look is ever granted: a second polkit
/// agent, a secret agent, a pairing agent, password checks.
pub const NEVER_SERVICES: [&str; 4] = ["polkit", "netagent", "auth", "pairing"];

/// The id of the look that is VictiDE's own (and "no look").
pub const DEFAULT_ID: &str = "victi";

/// The kind of a look.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Style,
    Parts,
    Shell,
    /// Made on another look, its base (`[base]`, `super::derived`).
    Derived,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Style => "style",
            Kind::Parts => "parts",
            Kind::Shell => "shell",
            Kind::Derived => "derived",
        }
    }
}

/// `[look]`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Meta {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub licence: String,
    #[serde(default)]
    pub description: String,
    pub kind: Kind,
    #[serde(default)]
    pub previews: Vec<String>,
}

/// `[requires]`.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Requires {
    #[serde(default)]
    pub victide: Option<String>,
    #[serde(default)]
    pub language: Option<String>,
}

/// A colour for both schemes, or one per scheme.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Schemed {
    One(String),
    Two { dark: String, light: String },
}

impl Schemed {
    pub fn dark(&self) -> &str {
        match self {
            Schemed::One(c) => c,
            Schemed::Two { dark, .. } => dark,
        }
    }
    pub fn light(&self) -> &str {
        match self {
            Schemed::One(c) => c,
            Schemed::Two { light, .. } => light,
        }
    }
}

/// `[style.motion]`: limen's `[motion]` and `[motion.shaders]`.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Motion {
    pub spring_stiffness: Option<f64>,
    pub damping_ratio: Option<f64>,
    /// `[motion] workspace`: how a switch of workspace is drawn.
    pub workspace: Option<crate::WorkspaceMotion>,
    pub open: Option<String>,
    pub close: Option<String>,
    pub resize: Option<String>,
    pub open_duration: Option<u32>,
    pub close_duration: Option<u32>,
    pub open_curve: Option<Curve>,
    pub close_curve: Option<Curve>,
}

impl Motion {
    pub fn is_empty(&self) -> bool {
        *self == Motion::default()
    }
    /// The shader files it names: (kind, path in the look).
    pub fn shaders(&self) -> Vec<(&'static str, &str)> {
        let mut out = Vec::new();
        for (k, v) in [("open", &self.open), ("close", &self.close), ("resize", &self.resize)] {
            if let Some(p) = v {
                out.push((k, p.as_str()));
            }
        }
        out
    }
}

/// `[style.fonts]`.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fonts {
    pub icons: Option<String>,
}

/// `[style]`.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Style {
    #[serde(default)]
    pub tokens: BTreeMap<String, toml::Value>,
    #[serde(default)]
    pub glass: BTreeMap<String, toml::Value>,
    #[serde(default)]
    pub theme: BTreeMap<String, toml::Value>,
    #[serde(default)]
    pub materials: BTreeMap<String, toml::Value>,
    #[serde(default)]
    pub colors: BTreeMap<String, Schemed>,
    #[serde(default)]
    pub palette: BTreeMap<String, Schemed>,
    #[serde(default)]
    pub motion: Motion,
    #[serde(default)]
    pub fonts: Fonts,
    pub wallpaper: Option<String>,
    #[serde(default)]
    pub material_files: Vec<String>,
}

impl Style {
    /// Nothing to write into the shell's files, push to metator or limen.
    pub fn is_empty(&self) -> bool {
        self.tokens.is_empty()
            && self.glass.is_empty()
            && self.theme.is_empty()
            && self.materials.is_empty()
            && self.colors.is_empty()
            && self.palette.is_empty()
            && self.motion.is_empty()
            && self.fonts.icons.is_none()
            && self.material_files.is_empty()
    }
}

/// `[parts.NAME]`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub scene: String,
    #[serde(default)]
    pub services: Vec<String>,
    #[serde(default)]
    pub run: Vec<String>,
    #[serde(default)]
    pub network: bool,
    #[serde(default)]
    pub why: String,
}

/// `[shell]`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShellSpec {
    pub entry: String,
    #[serde(default)]
    pub per_output: bool,
    #[serde(default)]
    pub satellites: Vec<String>,
    #[serde(default)]
    pub autostart: Vec<Vec<String>>,
    #[serde(default = "pleamar")]
    pub compat: String,
    #[serde(default)]
    pub keep: Vec<String>,
    #[serde(default)]
    pub services: Vec<String>,
    #[serde(default)]
    pub run: Vec<String>,
    #[serde(default)]
    pub network: bool,
    #[serde(default)]
    pub why: String,
    #[serde(default)]
    pub suggest: BTreeMap<String, toml::Value>,
    /// `[shell.msg]`: orders of `victi-shell msg` the shell answers in
    /// place of the parts it replaces, each the command that does it, run
    /// as its other programs are (`"launcher toggle" = ["pleamar", "--say",
    /// "vitreus", "emit launch_toggle"]`): VictiDE's own key bindings, which
    /// send those orders, then reach the shell.
    #[serde(default)]
    pub msg: BTreeMap<String, Vec<String>>,
    /// `[shell.optional]`: programs the shell uses that need not be
    /// installed, each with what stops working without it (`grim =
    /// "screenshots"`). The shell comes up without them; `victi-look info`
    /// and Settings' install dialog list the ones that are missing
    /// ([`super::missing_programs`]).
    #[serde(default)]
    pub optional: BTreeMap<String, String>,
    /// For a shell written for upstream pleamar that runs one copy of its
    /// entry per monitor (`screens: each max N` on the entry's top surface)
    /// and starts itself again to make N the monitors plugged in: VictiDE
    /// writes N (the outputs, at most this many) into its run copy before
    /// starting it, so it comes up fitting them instead of going away a few
    /// seconds after it appeared. 0: never.
    #[serde(default)]
    pub fit_screens: u32,
    /// For a shell that draws the wallpaper itself (`keep` without
    /// `wallpaper`): the command that shows a picture, the picture's path
    /// added at its end (`["awww", "img"]`). VictiDE runs it when the look
    /// comes up and whenever the wallpaper is chosen in its Settings or with
    /// `victi-shell msg wallpaper`, so the shell shows the person's choice
    /// and takes its colours from it. Empty: the shell's own choice only.
    #[serde(default)]
    pub wallpaper: Vec<String>,
    /// The shell shows VictiDE's settings in its own settings and changes
    /// them (`victi-shell msg settings …`, any of them, checked and written
    /// as VictiDE's Settings writes them). Said in one line by `victi-look
    /// info` and the install dialog; the supervisor refuses a change asked
    /// by a look that does not say it.
    #[serde(default)]
    pub settings: bool,
    /// `[shell.owns]`: VictiDE's settings that the shell has a control of
    /// its own for while it is applied, each with the name of its page
    /// that has it (`accent = "Theme"`). The settings interface says so on
    /// those rows (`owner`), so that a look that shows VictiDE's settings
    /// shows each of them once: its own control, and in VictiDE's row's
    /// place a way to it. Keys are settings' ids, or a part VictiDE's
    /// Settings draws (`open:appearance:pictures`).
    #[serde(default)]
    pub owns: BTreeMap<String, String>,
}

fn pleamar() -> String {
    "pleamar".into()
}

/// `[[suggest]]`: a setting offered, applied only if the person says yes.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Suggest {
    pub file: String,
    pub key: String,
    pub value: toml::Value,
    #[serde(default)]
    pub why: String,
}

/// `[[recommend]]`: a plugin the look recommends. Shown with the look; a
/// look never installs, enables or approves a plugin (docs/plugins.md, §12).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recommend {
    pub plugin: String,
    #[serde(default)]
    pub why: String,
}

/// Where the lock's own zone (the password field, its messages) or the
/// login screen's own card goes when a face is shown: one of a fixed set
/// of places (victi-session's docs/looks.md, "Faces"). A face chooses one;
/// it never draws there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Anchor {
    /// Centred across, a little below the middle (the lock's own place).
    #[default]
    Center,
    /// In the middle of the left third.
    LeftThird,
    /// In the middle of the right third.
    RightThird,
    /// Low in the bottom left corner.
    BottomLeft,
}

impl Anchor {
    pub const ALL: [Anchor; 4] = [
        Anchor::Center,
        Anchor::LeftThird,
        Anchor::RightThird,
        Anchor::BottomLeft,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Anchor::Center => "center",
            Anchor::LeftThird => "left-third",
            Anchor::RightThird => "right-third",
            Anchor::BottomLeft => "bottom-left",
        }
    }

    /// In words, for `victi-look info` and Settings.
    pub fn said(self) -> &'static str {
        match self {
            Anchor::Center => "in the middle",
            Anchor::LeftThird => "on the left",
            Anchor::RightThird => "on the right",
            Anchor::BottomLeft => "at the bottom left",
        }
    }
}

/// How wide the lock's zone is: one of three widths (the height is the
/// lock's own), scaled with the person's font size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ZoneSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl ZoneSize {
    pub fn name(self) -> &'static str {
        match self {
            ZoneSize::Small => "small",
            ZoneSize::Medium => "medium",
            ZoneSize::Large => "large",
        }
    }
}

/// Whether a face moves by itself (`time`, particles, an animated picture,
/// a shader reading the time): `still` faces are drawn when what they are
/// told changes (the minute, the battery) and are held still otherwise;
/// `continuous` ones are drawn up to the lock's frame cap, paused on
/// battery, while the monitors are off and with reduced motion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FaceMotion {
    #[default]
    Still,
    Continuous,
}

impl FaceMotion {
    pub fn name(self) -> &'static str {
        match self {
            FaceMotion::Still => "still",
            FaceMotion::Continuous => "continuous",
        }
    }
}

/// `[lock]` and `[greeter]`: the face a look gives the lock screen or the
/// login screen (a scene for everything around the password field), where
/// the program's own zone goes, and whether the face moves by itself.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScreenFace {
    pub face: Option<String>,
    #[serde(default)]
    pub anchor: Anchor,
    /// The lock's zone only; the login screen's card has its own size.
    #[serde(default)]
    pub size: ZoneSize,
    #[serde(default)]
    pub motion: FaceMotion,
}

/// Which of a look's two faces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaceOf {
    Lock,
    Greeter,
}

/// The whole of `look.toml`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub look: Meta,
    #[serde(default)]
    pub requires: Requires,
    #[serde(default)]
    pub style: Style,
    #[serde(default)]
    pub parts: BTreeMap<String, Part>,
    pub shell: Option<ShellSpec>,
    #[serde(default)]
    pub suggest: Vec<Suggest>,
    #[serde(default)]
    pub lock: ScreenFace,
    #[serde(default)]
    pub greeter: ScreenFace,
    /// The earlier spelling (`[face] lock = …`), refused with the new one.
    #[serde(default)]
    face: Option<toml::Value>,
    #[serde(default)]
    pub recommend: Vec<Recommend>,
    #[serde(default)]
    /// `[options.KEY]`: the look's own options, in the schema plugins use
    /// (`crate::options`): shown with VictiDE's settings while the look is
    /// applied (rows `look:ID:KEY` of Appearance), kept in victi.toml
    /// (`[look.options.ID]`), told to the look's scenes as `opt.KEY`.
    pub options: crate::options::Schema,
    /// `[effects.HOOK]`: shaders for the compositor's hooks (`crate::fx`).
    #[serde(default)]
    pub effects: BTreeMap<String, crate::fx::Declared>,
    /// `[base]`: a derived look's base (`super::derived`).
    #[serde(default)]
    pub base: Option<super::derived::Base>,
    /// `[components.NAME]`: a derived look's scenes for its base's
    /// extension points.
    #[serde(default)]
    pub components: BTreeMap<String, super::derived::Component>,
    /// `[arrangement]`: a derived look's default arrangement of its base's
    /// places (`crate::arrange::Arrangement`).
    #[serde(default)]
    pub arrangement: toml::Table,
}

/// Whether `id` is a look id: dot-separated labels of `a-z0-9-`, each
/// starting and ending with a letter or digit, 1 to 64 bytes in all.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id.split('.').all(|label| {
            !label.is_empty()
                && label
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                && !label.starts_with('-')
                && !label.ends_with('-')
        })
}

/// VictiDE's own ids: only the system folder may hold them.
pub fn reserved_id(id: &str) -> bool {
    id == "victi" || id.starts_with("victi-") || id == "org.victide" || id.starts_with("org.victide.")
}

/// A path inside a look: relative, no `..`, `.` or empty component, no `\`.
pub fn valid_inner_path(p: &str) -> bool {
    !p.is_empty()
        && !p.starts_with('/')
        && !p.contains('\\')
        && !p.contains('\0')
        && p.len() <= 255
        && p.split('/').all(|c| !c.is_empty() && c != "." && c != "..")
}

/// The settings files a `[[suggest]]` may name.
pub const SUGGEST_FILES: [&str; 4] = ["victi.toml", "shell.toml", "metator.toml", "limen.toml"];

impl Manifest {
    /// Reads and checks `look.toml`'s text (not the files it names: see
    /// [`super::check_dir`]).
    pub fn parse(text: &str) -> Result<Manifest, String> {
        let m: Manifest = toml::from_str(text).map_err(|e| format!("look.toml: {}", e.message()))?;
        m.validate()?;
        Ok(m)
    }

    pub fn version(&self) -> Version {
        Version::parse(&self.look.version, false).unwrap_or(Version(0, 0, 0))
    }

    pub fn victide_range(&self) -> Option<Range> {
        self.requires.victide.as_deref().and_then(|r| Range::parse(r).ok())
    }

    pub fn language(&self) -> Option<Level> {
        self.requires.language.as_deref().and_then(|l| Level::parse(l).ok())
    }

    /// Why this VictiDE cannot apply it (`victide` its version, `language`
    /// the running scaena's level when known), or `None`.
    pub fn unmet(&self, victide: Version, language: Option<Level>) -> Option<String> {
        if let Some(r) = self.victide_range()
            && !r.holds(victide)
        {
            return Some(match r.lowest() {
                Some(v) if v > victide => format!("needs VictiDE {v} or newer"),
                // This VictiDE is past what the look was made for: a newer
                // package of the look is what helps, not an older VictiDE.
                _ => format!(
                    "was made for VictiDE {} and needs a newer package of it to run with VictiDE {victide}",
                    self.requires.victide.as_deref().unwrap_or("")
                ),
            });
        }
        if let (Some(need), Some(have)) = (self.language(), language)
            && need > have
        {
            return Some(format!("needs scene language {need} (this scaena has {have})"));
        }
        None
    }

    /// Every check that needs only the manifest.
    pub fn validate(&self) -> Result<(), String> {
        let m = &self.look;
        if !valid_id(&m.id) {
            return Err(format!(
                "look.id \"{}\": use lower-case letters, digits and '-' in dot-separated parts (org.example.aurora), at most 64 bytes",
                m.id
            ));
        }
        if m.name.trim().is_empty() || m.name.chars().count() > 80 || m.name.chars().any(char::is_control) {
            return Err("look.name must be 1 to 80 characters with no control characters".into());
        }
        Version::parse(&m.version, false).map_err(|e| format!("look.version: {e}"))?;
        if m.description.len() > 4096 || m.author.len() > 200 || m.licence.len() > 200 {
            return Err("look.description, author or licence is too long".into());
        }
        if m.previews.len() > 8 {
            return Err("look.previews: at most 8 pictures".into());
        }
        for p in &m.previews {
            self.inner(p, "look.previews")?;
            if !is_picture_name(p) {
                return Err(format!("look.previews: \"{p}\" is not a .png, .jpg or .webp picture"));
            }
        }
        if let Some(r) = &self.requires.victide {
            Range::parse(r)?;
        }
        if let Some(l) = &self.requires.language {
            Level::parse(l).map_err(|e| format!("requires.language: {e}"))?;
        }
        self.validate_style()?;
        self.validate_kind()?;
        super::derived::validate(self)?;
        self.validate_options()?;
        if let Some(sh) = &self.shell {
            for (id, page) in &sh.owns {
                let known = crate::settings::catalog::setting(id).is_some()
                    || id.strip_prefix("open:").is_some_and(|rest| {
                        rest.split_once(':').is_some_and(|(page, part)| {
                            crate::settings::catalog::Page::from_id(page)
                                .is_some_and(|p| crate::settings::iface::elsewhere(p).iter().any(|e| e.0 == part))
                        })
                    });
                if !known {
                    return Err(format!("shell.owns.{id}: not one of VictiDE's settings"));
                }
                if page.trim().is_empty() || page.chars().count() > 40 || page.chars().any(char::is_control) {
                    return Err(format!(
                        "shell.owns.{id}: the name of the shell's page that has it, 1 to 40 characters"
                    ));
                }
            }
        }
        for s in &self.suggest {
            if !SUGGEST_FILES.contains(&s.file.as_str()) {
                return Err(format!(
                    "suggest: \"{}\" is not one of {}",
                    s.file,
                    SUGGEST_FILES.join(", ")
                ));
            }
            if s.key.is_empty() || s.key.split('.').any(str::is_empty) {
                return Err(format!("suggest: \"{}\" is not a key path like bar.position", s.key));
            }
            super::suggest::check(s)?;
        }
        if self.recommend.len() > 16 {
            return Err("recommend: at most 16 plugins".into());
        }
        for r in &self.recommend {
            if !valid_id(&r.plugin) {
                return Err(format!("recommend: \"{}\" is not a plugin id", r.plugin));
            }
            if r.why.chars().count() > 200 || r.why.chars().any(char::is_control) {
                return Err(format!(
                    "recommend.{}: why is one line of at most 200 characters",
                    r.plugin
                ));
            }
        }
        crate::options::validate(&self.options)?;
        crate::fx::check_all(&self.effects, &|p| self.inner(p, "the shader"), &|key| {
            self.options.get(key).map(|o| crate::fx::numeric(o.kind))
        })?;
        if self.face.is_some() {
            return Err(
                "[face] is written [lock] face = \"face/lock.scn\" and [greeter] face = \"face/greeter.scn\" now, with the zone's anchor and the motion beside it"
                    .into(),
            );
        }
        for (what, s) in [("lock", &self.lock), ("greeter", &self.greeter)] {
            match &s.face {
                Some(p) => {
                    self.inner(p, &format!("{what}.face"))?;
                    if !p.ends_with(".scn") && !p.ends_with(".plm") {
                        return Err(format!("{what}.face: \"{p}\" is not a scene (.scn)"));
                    }
                }
                None if *s != ScreenFace::default() => {
                    return Err(format!(
                        "[{what}]: an anchor, a size or a motion without a face (face = \"face/{what}.scn\")"
                    ));
                }
                None => {}
            }
        }
        if self.greeter.size != ZoneSize::default() {
            return Err("greeter.size: the login screen's card has its own size".into());
        }
        Ok(())
    }

    /// A face of this look: its scene, its anchor, its size and its motion.
    pub fn face_of(&self, which: FaceOf) -> Option<(&str, &ScreenFace)> {
        let s = match which {
            FaceOf::Lock => &self.lock,
            FaceOf::Greeter => &self.greeter,
        };
        s.face.as_deref().map(|f| (f, s))
    }

    /// Whether it has a face for the lock or the login screen.
    pub fn has_face(&self) -> bool {
        self.lock.face.is_some() || self.greeter.face.is_some()
    }

    fn inner(&self, p: &str, what: &str) -> Result<(), String> {
        if valid_inner_path(p) {
            Ok(())
        } else {
            Err(format!(
                "{what}: \"{p}\" must be a path inside the look (relative, no '..')"
            ))
        }
    }

    fn validate_style(&self) -> Result<(), String> {
        let s = &self.style;
        for (table, map) in [
            ("tokens", &s.tokens),
            ("glass", &s.glass),
            ("theme", &s.theme),
            ("materials", &s.materials),
        ] {
            for (name, value) in map {
                if !super::style::valid_name(name) {
                    return Err(format!("style.{table}.{name}: not a name of the shell's files"));
                }
                super::style::Literal::from_toml(value).map_err(|e| format!("style.{table}.{name}: {e}"))?;
            }
        }
        for (role, c) in &s.colors {
            if !super::style::COLOR_ROLES.contains(&role.as_str()) {
                return Err(format!(
                    "style.colors.{role}: not a colour role (one of {})",
                    super::style::COLOR_ROLES.join(", ")
                ));
            }
            for v in [c.dark(), c.light()] {
                v.parse::<crate::Color>()
                    .map_err(|e| format!("style.colors.{role}: {e}"))?;
            }
        }
        for (name, c) in &s.palette {
            if !crate::Palette::NAMES.contains(&name.as_str()) {
                return Err(format!(
                    "style.palette.{name}: not a frame colour (one of {})",
                    crate::Palette::NAMES.join(", ")
                ));
            }
            for v in [c.dark(), c.light()] {
                v.parse::<crate::Color>()
                    .map_err(|e| format!("style.palette.{name}: {e}"))?;
            }
        }
        let mo = &s.motion;
        if let Some(k) = mo.spring_stiffness
            && !(10.0..=10000.0).contains(&k)
        {
            return Err(format!(
                "style.motion.spring_stiffness must be between 10 and 10000, found {k}"
            ));
        }
        if let Some(d) = mo.damping_ratio
            && !(0.1..=5.0).contains(&d)
        {
            return Err(format!(
                "style.motion.damping_ratio must be between 0.1 and 5, found {d}"
            ));
        }
        for d in [mo.open_duration, mo.close_duration].into_iter().flatten() {
            if !(50..=5000).contains(&d) {
                return Err(format!(
                    "style.motion: a duration must be between 50 and 5000 ms, found {d}"
                ));
            }
        }
        for (kind, p) in mo.shaders() {
            self.inner(p, &format!("style.motion.{kind}"))?;
            if !p.ends_with(".wgsl") {
                return Err(format!("style.motion.{kind}: \"{p}\" is not a .wgsl file"));
            }
        }
        if let Some(f) = &s.fonts.icons {
            self.inner(f, "style.fonts.icons")?;
            if !(f.ends_with(".ttf") || f.ends_with(".otf")) {
                return Err(format!("style.fonts.icons: \"{f}\" is not a .ttf or .otf font"));
            }
        }
        if let Some(w) = &s.wallpaper {
            self.inner(w, "style.wallpaper")?;
            if !is_picture_name(w) {
                return Err(format!("style.wallpaper: \"{w}\" is not a .png, .jpg or .webp picture"));
            }
        }
        for f in &s.material_files {
            self.inner(f, "style.material_files")?;
            if !f.ends_with(".wgsl") {
                return Err(format!("style.material_files: \"{f}\" is not a .wgsl file"));
            }
        }
        Ok(())
    }

    fn validate_options(&self) -> Result<(), String> {
        if self.options.is_empty() {
            return Ok(());
        }
        // A style look's own effects are the only part of it that reads them
        // (`params = ["option:KEY"]`).
        if self.look.kind == Kind::Style && self.effects.is_empty() {
            return Err("a style look without [effects] has no [options]: nothing of its own would read them".into());
        }
        crate::options::validate(&self.options)
    }

    fn validate_kind(&self) -> Result<(), String> {
        for name in self.parts.keys() {
            if let Some((_, why)) = NEVER.iter().find(|(n, _)| n == name) {
                return Err(format!(
                    "parts.{name}: no look may replace this part ({why}); a look restyles it through its style"
                ));
            }
            if !REPLACEABLE.contains(&name.as_str()) {
                return Err(format!(
                    "parts.{name}: not a part of the shell (one of {})",
                    REPLACEABLE.join(", ")
                ));
            }
        }
        for (name, part) in &self.parts {
            self.inner(&part.scene, &format!("parts.{name}.scene"))?;
            check_services(&part.services, &format!("parts.{name}.services"))?;
        }
        match self.look.kind {
            Kind::Style => {
                if !self.parts.is_empty() {
                    return Err("a style look has no [parts]: make it kind = \"parts\"".into());
                }
                if self.shell.is_some() {
                    return Err("a style look has no [shell]: make it kind = \"shell\"".into());
                }
            }
            Kind::Parts => {
                if self.parts.is_empty() {
                    return Err("a parts look names at least one part ([parts.bar] …)".into());
                }
                if self.shell.is_some() {
                    return Err("a parts look has no [shell]".into());
                }
            }
            Kind::Shell => {
                let Some(sh) = &self.shell else {
                    return Err("a shell look has a [shell] table".into());
                };
                if !self.parts.is_empty() {
                    return Err("a shell look has no [parts]: its [shell] replaces them".into());
                }
                if sh.compat != "pleamar" {
                    return Err(format!(
                        "shell.compat \"{}\": the one compatibility mode is \"pleamar\"",
                        sh.compat
                    ));
                }
                self.inner(&sh.entry, "shell.entry")?;
                for s in &sh.satellites {
                    self.inner(s, "shell.satellites")?;
                }
                for k in &sh.keep {
                    if !REPLACEABLE.contains(&k.as_str()) {
                        return Err(format!(
                            "shell.keep: \"{k}\" is not a replaceable part (the lock and the dialogs are always kept)"
                        ));
                    }
                }
                for cmd in &sh.autostart {
                    let Some(prog) = cmd.first() else {
                        return Err("shell.autostart: an empty command".into());
                    };
                    if prog.contains('/') && !(prog.starts_with("bin/") && valid_inner_path(prog)) {
                        return Err(format!(
                            "shell.autostart: \"{prog}\" must be a program's name or a file of the look's bin/"
                        ));
                    }
                }
                for (order, cmd) in &sh.msg {
                    let part = order.split_whitespace().next().unwrap_or("");
                    if !REPLACEABLE.contains(&part) {
                        return Err(format!(
                            "shell.msg.\"{order}\": an order of a replaceable part (bar, launcher, osd, session…)"
                        ));
                    }
                    if sh.keep.iter().any(|k| k == part) {
                        return Err(format!("shell.msg.\"{order}\": the {part} is kept, it answers itself"));
                    }
                    let Some(prog) = cmd.first() else {
                        return Err(format!("shell.msg.\"{order}\": an empty command"));
                    };
                    if prog.contains('/') && !(prog.starts_with("bin/") && valid_inner_path(prog)) {
                        return Err(format!(
                            "shell.msg.\"{order}\": \"{prog}\" must be a program's name or a file of the look's bin/"
                        ));
                    }
                }
                if let Some(prog) = sh.wallpaper.first() {
                    if prog.contains('/') && !(prog.starts_with("bin/") && valid_inner_path(prog)) {
                        return Err(format!(
                            "shell.wallpaper: \"{prog}\" must be a program's name or a file of the look's bin/"
                        ));
                    }
                    if sh.keep.iter().any(|k| k == "wallpaper") {
                        return Err("shell.wallpaper: the wallpaper is kept, VictiDE draws it".into());
                    }
                }
                check_services(&sh.services, "shell.services")?;
                for key in sh.suggest.keys() {
                    if key != "fixed_workspaces" {
                        return Err(format!("shell.suggest.{key}: only fixed_workspaces is known"));
                    }
                }
            }
            // Its rules: super::derived::validate.
            Kind::Derived => {}
        }
        Ok(())
    }

    /// Whether applying it needs the person's approval of what it asks: a
    /// look that runs logic, or a derived look with components of its own
    /// (one with neither is approved like a style).
    pub fn needs_approval(&self) -> bool {
        match self.look.kind {
            Kind::Style => false,
            Kind::Derived => !self.components.is_empty(),
            Kind::Parts | Kind::Shell => true,
        }
    }
}

/// A service list a look declares must not name one never granted.
pub fn check_services(list: &[String], what: &str) -> Result<(), String> {
    for s in list {
        if let Some(bad) = never_service(s) {
            return Err(format!("{what}: \"{s}\" is never granted to a look ({bad})"));
        }
    }
    Ok(())
}

/// Why `service` (as a scene's permissions write it) is never granted.
pub fn never_service(service: &str) -> Option<&'static str> {
    let base = service.split(['.', ':']).next().unwrap_or(service);
    if NEVER_SERVICES.contains(&base) {
        return Some(match base {
            "polkit" => "the session has one polkit agent: VictiDE's",
            "netagent" => "the session has one network secret agent: VictiDE's",
            "auth" => "checking passwords is the lock's",
            _ => "pairing devices is VictiDE's dialog's",
        });
    }
    if let Some(target) = service.strip_prefix("say:")
        && (target == "*"
            || target.starts_with("victi-lock")
            || target.starts_with("scaena-host")
            || target.starts_with("victi-host"))
    {
        return Some("it would reach the lock or the shell's hosts");
    }
    None
}

pub fn is_picture_name(p: &str) -> bool {
    let l = p.to_ascii_lowercase();
    l.ends_with(".png") || l.ends_with(".jpg") || l.ends_with(".jpeg") || l.ends_with(".webp")
}
