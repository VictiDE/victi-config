//! `shell.toml`: what the shell shows (bar, notifications, launcher, and the
//! features of `features.rs`), when the screen locks and the extra scenes its
//! supervisor starts.

use std::borrow::Borrow;
use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;
use std::time::Duration;

use serde::de::{self, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::features::{
    BluetoothConfig, ClipboardConfig, HostConfig, NetworkConfig, NightLightConfig, NightLightSchedule, OsdConfig,
    PlayerConfig, PolkitConfig, ScreenshotConfig, SessionConfig, UpdatesConfig, WallpaperConfig, WallpaperMode,
    WelcomeConfig,
};

// ------------------------------------------------------------------ bar ---

/// Which edge the bar sits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BarPosition {
    #[default]
    Top,
    Bottom,
}

/// The modules the bar can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BarModule {
    Workspaces,
    Title,
    Clock,
    Tray,
    Battery,
    Network,
    Volume,
    /// The night light's switch (`[night_light]`).
    NightLight,
}

impl BarModule {
    /// Every module, in the order they are documented.
    pub const ALL: [BarModule; 8] = [
        BarModule::Workspaces,
        BarModule::Title,
        BarModule::Clock,
        BarModule::Tray,
        BarModule::Battery,
        BarModule::Network,
        BarModule::Volume,
        BarModule::NightLight,
    ];

    /// The name used in the file.
    pub const fn name(self) -> &'static str {
        match self {
            BarModule::Workspaces => "workspaces",
            BarModule::Title => "title",
            BarModule::Clock => "clock",
            BarModule::Tray => "tray",
            BarModule::Battery => "battery",
            BarModule::Network => "network",
            BarModule::Volume => "volume",
            BarModule::NightLight => "night_light",
        }
    }
}

impl FromStr for BarModule {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        BarModule::ALL.into_iter().find(|m| m.name() == s).ok_or_else(|| {
            let known: Vec<&str> = BarModule::ALL.iter().map(|m| m.name()).collect();
            format!("unknown bar module \"{s}\" (known: {})", known.join(", "))
        })
    }
}

impl fmt::Display for BarModule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl Serialize for BarModule {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.name())
    }
}

impl<'de> Deserialize<'de> for BarModule {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?.parse().map_err(de::Error::custom)
    }
}

/// Which outputs get a bar: `"all"`, or a list of connector names.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum BarOutputs {
    #[default]
    All,
    Named(Vec<String>),
}

impl BarOutputs {
    /// Whether the output with this connector name gets a bar.
    pub fn includes(&self, output: &str) -> bool {
        match self {
            BarOutputs::All => true,
            BarOutputs::Named(names) => names.iter().any(|n| n == output),
        }
    }
}

impl Serialize for BarOutputs {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            BarOutputs::All => s.serialize_str("all"),
            BarOutputs::Named(names) => names.serialize(s),
        }
    }
}

impl<'de> Deserialize<'de> for BarOutputs {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = BarOutputs;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("\"all\" or a list of output names")
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<BarOutputs, E> {
                if v == "all" {
                    Ok(BarOutputs::All)
                } else {
                    Err(E::custom(format!(
                        "outputs must be \"all\" or a list of output names, found \"{v}\""
                    )))
                }
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<BarOutputs, A::Error> {
                let mut names: Vec<String> = Vec::new();
                while let Some(n) = seq.next_element::<String>()? {
                    if n.trim().is_empty() {
                        return Err(de::Error::custom("outputs must not contain an empty name"));
                    }
                    names.push(n);
                }
                if names.is_empty() {
                    return Err(de::Error::custom(
                        "outputs must not be an empty list (use \"all\" for every output)",
                    ));
                }
                Ok(BarOutputs::Named(names))
            }
        }
        d.deserialize_any(V)
    }
}

fn bar_height<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    super::ranged_int(d, "height", 16, 256)
}

/// The strftime conversions `format` may use (after `%` and optional flags).
const STRFTIME: &str = "aAbBcCdDeFgGhHIjmMnpPrRStTuUVwWxXyYzZ%";

/// Checks a strftime string: non-empty, and every `%` starts a known conversion.
pub(super) fn check_strftime(s: &str) -> Result<(), String> {
    if s.is_empty() {
        return Err("format must not be empty".to_owned());
    }
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '%' {
            continue;
        }
        let mut spelled = String::from("%");
        if let Some(&flag) = chars.peek().filter(|f| "-_0^#:".contains(**f)) {
            spelled.push(flag);
            chars.next();
        }
        match chars.next() {
            None => return Err(format!("format ends with a lone \"{spelled}\"")),
            Some(k) if STRFTIME.contains(k) => {}
            Some(k) => {
                spelled.push(k);
                return Err(format!("format has an unknown conversion \"{spelled}\""));
            }
        }
    }
    Ok(())
}

fn clock_format<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let v = String::deserialize(d)?;
    check_strftime(&v).map(|()| v).map_err(de::Error::custom)
}

/// The `[bar.clock]` table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClockConfig {
    /// A strftime string.
    #[serde(deserialize_with = "clock_format")]
    pub format: String,
    /// Show the date next to the time.
    pub show_date: bool,
}

impl Default for ClockConfig {
    fn default() -> Self {
        ClockConfig {
            format: "%H:%M".to_owned(),
            show_date: true,
        }
    }
}

/// The `[bar]` table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BarConfig {
    pub enabled: bool,
    pub position: BarPosition,
    /// The height of the bar's islands, logical pixels, 16 to 256. The bar
    /// keeps that and a gap of 8 px on either side (46 px at 30). In a file
    /// of version 1 it was the bar's whole height ([`version_1_readings`]).
    #[serde(deserialize_with = "bar_height")]
    pub height: u32,
    pub outputs: BarOutputs,
    pub modules_left: Vec<BarModule>,
    pub modules_center: Vec<BarModule>,
    pub modules_right: Vec<BarModule>,
    pub clock: ClockConfig,
}

impl Default for BarConfig {
    fn default() -> Self {
        BarConfig {
            enabled: true,
            position: BarPosition::Top,
            height: 30,
            outputs: BarOutputs::All,
            modules_left: vec![BarModule::Workspaces, BarModule::Title],
            modules_center: vec![BarModule::Clock],
            modules_right: vec![
                BarModule::Tray,
                BarModule::NightLight,
                BarModule::Network,
                BarModule::Volume,
                BarModule::Battery,
            ],
            clock: ClockConfig::default(),
        }
    }
}

// ------------------------------------------- notifications and launcher ---

/// A corner of the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Corner {
    TopLeft,
    #[default]
    TopRight,
    BottomLeft,
    BottomRight,
}

fn timeout_ms<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    super::ranged_int(d, "timeout_ms", 0, 600_000)
}

fn max_visible<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    super::ranged_int(d, "max_visible", 1, 20)
}

/// The `[notifications]` table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NotificationsConfig {
    pub enabled: bool,
    pub position: Corner,
    /// How long a popup stays, in milliseconds, up to 600000; 0 keeps it until dismissed.
    #[serde(deserialize_with = "timeout_ms")]
    pub timeout_ms: u32,
    /// Popups shown at once, 1 to 20; the rest wait.
    #[serde(deserialize_with = "max_visible")]
    pub max_visible: u32,
    /// Hold every popup but critical ones (they still reach the notification
    /// centre). This is the state at start; the shell's switch changes it for
    /// the running session only.
    pub do_not_disturb: bool,
}

impl Default for NotificationsConfig {
    fn default() -> Self {
        NotificationsConfig {
            enabled: true,
            position: Corner::TopRight,
            timeout_ms: 5000,
            max_visible: 5,
            do_not_disturb: false,
        }
    }
}

fn terminal<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    let v = Vec::<String>::deserialize(d)?;
    // Empty: the default terminal. A program named must be a program.
    if v.first().is_some_and(|p| p.trim().is_empty()) {
        Err(de::Error::custom("terminal needs a non-empty command"))
    } else {
        Ok(v)
    }
}

/// The `[launcher]` table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LauncherConfig {
    pub enabled: bool,
    /// The program and its arguments, for entries that run in a terminal;
    /// empty, the default terminal (`xdg-terminals.list`, through
    /// `victi-shell terminal`).
    #[serde(deserialize_with = "terminal")]
    pub terminal: Vec<String>,
    /// Finding files by name (`[launcher.files]`).
    pub files: FilesConfig,
}

impl Default for LauncherConfig {
    fn default() -> Self {
        LauncherConfig {
            enabled: true,
            terminal: Vec::new(),
            files: FilesConfig::default(),
        }
    }
}

fn folders<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    let v = Vec::<String>::deserialize(d)?;
    for f in &v {
        // A folder is a whole path, or one in the home folder; a relative
        // one would depend on where the shell happened to start.
        if !(f == "~" || f.starts_with("~/") || f.starts_with('/')) || f.contains('\0') {
            return Err(de::Error::custom(format!(
                "folders: \"{f}\" is not a full path (start it with / or ~/)"
            )));
        }
    }
    Ok(v)
}

fn exclude<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    let v = Vec::<String>::deserialize(d)?;
    if v.iter().any(|p| p.trim().is_empty() || p.contains('\0')) {
        return Err(de::Error::custom("exclude: a pattern cannot be empty"));
    }
    Ok(v)
}

fn home_depth<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    super::ranged_int(d, "home_depth", 0, 8)
}

fn max_files<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    super::ranged_int(d, "max_files", 1000, 10_000_000)
}

/// The `[launcher.files]` table: the launcher finds files by their names
/// (never by what is in them) in an index the shell keeps of these folders,
/// on this machine only (`$XDG_CACHE_HOME/victi-shell/files.idx`, readable by
/// the user alone), kept up to date as files come and go.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FilesConfig {
    /// Off: no index, no folder read, nothing kept on disk.
    pub enabled: bool,
    /// The person's own folders (the XDG user folders: Desktop, Documents,
    /// Downloads, Music, Pictures, Videos, wherever `user-dirs.dirs` puts
    /// them) all the way down, and the home folder itself to `home_depth`.
    pub user_folders: bool,
    /// How deep the home folder itself is searched with `user_folders`, 0
    /// to 8 (0: not at all; 1: what is directly in it).
    #[serde(deserialize_with = "home_depth")]
    pub home_depth: u32,
    /// More folders searched, all the way down: full paths or `~/…`.
    #[serde(deserialize_with = "folders")]
    pub folders: Vec<String>,
    /// Names left out, and everything under a folder of such a name: globs
    /// (`*` any letters, `?` one); one with a `/` is matched against the
    /// whole path, `~/` for the home folder, `**` crossing folders. A list
    /// written here replaces this default list.
    #[serde(deserialize_with = "exclude")]
    pub exclude: Vec<String>,
    /// Hidden files and folders (a name starting with a dot) too.
    pub hidden: bool,
    /// At most this many files and folders are kept, 1000 to 10000000.
    #[serde(deserialize_with = "max_files")]
    pub max_files: u32,
    /// Also ask `plocate` (where it is installed) for files of the home folder
    /// outside these folders.
    pub locate: bool,
}

impl FilesConfig {
    /// What `exclude` leaves out unless it is written: the folders programs
    /// make for themselves (builds, version control, caches) and files no one
    /// looks for by name.
    pub const DEFAULT_EXCLUDE: [&'static str; 18] = [
        "node_modules",
        "target",
        "__pycache__",
        ".git",
        ".hg",
        ".svn",
        "venv",
        ".venv",
        "Cache",
        "cache",
        "*.pyc",
        "*.o",
        "*.class",
        "*.swp",
        "*~",
        "*.tmp",
        "*.part",
        "*.crdownload",
    ];
}

impl Default for FilesConfig {
    fn default() -> Self {
        FilesConfig {
            enabled: true,
            user_folders: true,
            home_depth: 2,
            folders: Vec::new(),
            exclude: FilesConfig::DEFAULT_EXCLUDE.iter().map(|s| (*s).to_owned()).collect(),
            hidden: false,
            max_files: 500_000,
            locate: false,
        }
    }
}

// ----------------------------------------------------------------- dock ---

/// When the dock hides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DockHide {
    /// Shown while no window on its output's shown workspace covers it;
    /// otherwise slid below the edge until the pointer comes to the edge.
    #[default]
    UnderWindows,
    /// Always slid away until the pointer comes to the edge.
    Always,
    /// Always shown.
    Never,
}

/// A desktop file id, as `pinned` lists them: the file's name without
/// `.desktop` (a written `.desktop` is dropped), with no `/` and no spaces.
fn check_desktop_id(id: &str) -> Result<String, String> {
    let id = id.trim();
    let id = id.strip_suffix(".desktop").unwrap_or(id);
    if id.is_empty() {
        return Err("pinned must not contain an empty name".to_owned());
    }
    if id.contains('/') || id.chars().any(char::is_whitespace) {
        return Err(format!(
            "pinned lists desktop file ids (\"firefox\", \"org.gnome.Nautilus\"), not paths or commands, found \"{id}\""
        ));
    }
    Ok(id.to_owned())
}

fn pinned<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    let raw = Vec::<String>::deserialize(d)?;
    let mut out: Vec<String> = Vec::with_capacity(raw.len());
    for r in raw {
        let id = check_desktop_id(&r).map_err(de::Error::custom)?;
        if out.contains(&id) {
            return Err(de::Error::custom(format!("pinned lists \"{id}\" more than once")));
        }
        out.push(id);
    }
    Ok(out)
}

fn icon_size<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    super::ranged_int(d, "icon_size", 24, 128)
}

fn magnification<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    super::ranged(d, "magnification", 1.0, 2.5)
}

/// The `[dock]` table: a strip of programs at the bottom of every output.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DockConfig {
    pub enabled: bool,
    /// Which outputs get a dock: `"all"` or a list of connector names.
    pub outputs: BarOutputs,
    /// The programs kept in the dock, in order, by desktop file id.
    #[serde(deserialize_with = "pinned")]
    pub pinned: Vec<String>,
    /// An icon's size at rest, in logical pixels, 24 to 128.
    #[serde(deserialize_with = "icon_size")]
    pub icon_size: u32,
    /// How much the icon under the pointer grows, 1.0 (not at all) to 2.5.
    #[serde(deserialize_with = "magnification")]
    pub magnification: f64,
    pub hide: DockHide,
    /// The button that opens the launcher, first in the dock.
    pub launcher_button: bool,
}

// `magnification` is a finite number (the loader refuses anything else), so
// equality is total.
impl Eq for DockConfig {}

impl Default for DockConfig {
    fn default() -> Self {
        DockConfig {
            enabled: true,
            outputs: BarOutputs::All,
            pinned: Vec::new(),
            icon_size: 44,
            magnification: 1.4,
            hide: DockHide::UnderWindows,
            launcher_button: true,
        }
    }
}

// ----------------------------------------------------------------- lock ---

fn idle_after<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    super::ranged_int(d, "idle_after", 0, 86_400)
}

fn monitors_off_after<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    super::ranged_int(d, "monitors_off_after", 0, 86_400)
}

fn keep_warm<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    super::ranged_int(d, "keep_warm", 0, 3_600)
}

/// Checks a PAM service name: the name of a file in `/etc/pam.d`.
fn check_pam_service(s: &str) -> Result<(), String> {
    if s.trim().is_empty() {
        return Err("pam_service must not be empty".to_owned());
    }
    let plausible =
        !s.starts_with('.') && s.len() <= 255 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b));
    if plausible {
        Ok(())
    } else {
        Err(format!(
            "pam_service is the name of a file in /etc/pam.d: letters, digits, \"-\", \"_\" and \".\", not starting with \".\", found \"{s}\""
        ))
    }
}

fn pam_service<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let v = String::deserialize(d)?;
    check_pam_service(&v).map(|()| v).map_err(de::Error::custom)
}

/// The `[lock]` table: when the screen locks and how the lock screen checks
/// the password.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LockConfig {
    /// Lock after this many seconds without input, up to 86400 (a day); 0 never.
    #[serde(deserialize_with = "idle_after")]
    pub idle_after: u32,
    /// Power the monitors off after this many seconds without input, up to
    /// 86400; 0 never. Counted from the last input, like `idle_after`, so
    /// with the defaults the screen locks after 5 minutes and goes dark
    /// after 10. Any input wakes them; a video player that inhibits idling
    /// keeps them on.
    #[serde(deserialize_with = "monitors_off_after")]
    pub monitors_off_after: u32,
    /// The PAM service the lock screen authenticates with (`/etc/pam.d/<name>`).
    #[serde(deserialize_with = "pam_service")]
    pub pam_service: String,
    /// Lock before the system suspends or hibernates.
    pub lock_before_sleep: bool,
    /// Seconds the lock screen stays ready on the graphics card after an
    /// unlock, so a lock soon after is quick, up to 3600; 0 lets go of it at
    /// once (the memory and threads the driver holds, until the next lock).
    #[serde(deserialize_with = "keep_warm")]
    pub keep_warm: u32,
    /// The lock screen wears the face of the look in use, if it has one
    /// (everything around the password field; the field, the password and
    /// the keyboard stay the lock's own). Off: the lock's own face always.
    pub follow_look: bool,
    /// A look's face on the lock screen may show the title of what plays.
    /// Off, it is told only whether something plays.
    pub media_title: bool,
}

impl LockConfig {
    /// `idle_after` as a duration; `None` when it is 0 (never lock when idle).
    pub fn idle_timeout(&self) -> Option<Duration> {
        (self.idle_after > 0).then(|| Duration::from_secs(u64::from(self.idle_after)))
    }

    /// `monitors_off_after` as a duration; `None` when it is 0 (never).
    pub fn monitors_off_timeout(&self) -> Option<Duration> {
        (self.monitors_off_after > 0).then(|| Duration::from_secs(u64::from(self.monitors_off_after)))
    }

    /// `keep_warm` as a duration (zero: let go at once).
    pub fn keep_warm_for(&self) -> Duration {
        Duration::from_secs(u64::from(self.keep_warm))
    }
}

impl Default for LockConfig {
    fn default() -> Self {
        LockConfig {
            idle_after: 300,
            monitors_off_after: 600,
            pam_service: "victi-lock".to_owned(),
            lock_before_sleep: true,
            keep_warm: 60,
            follow_look: true,
            media_title: false,
        }
    }
}

// ----------------------------------------------------------- components ---

/// The name of an extra component: letters, digits, `-` and `_`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ComponentName(String);

impl ComponentName {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for ComponentName {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        if !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
            Ok(ComponentName(s.to_owned()))
        } else {
            Err(format!(
                "a component name has letters, digits, \"-\" and \"_\" only, found \"{s}\""
            ))
        }
    }
}

impl fmt::Display for ComponentName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Borrow<str> for ComponentName {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl Serialize for ComponentName {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for ComponentName {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?.parse().map_err(de::Error::custom)
    }
}

fn scene<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    super::non_empty(d, "scene")
}

fn yes() -> bool {
    true
}

/// One entry of `[components]`: `name = { enabled = true, scene = "path" }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComponentConfig {
    #[serde(default = "yes")]
    pub enabled: bool,
    /// Path of the scene file to start (required).
    #[serde(deserialize_with = "scene")]
    pub scene: String,
}

/// The names of the built-in features: each is a table of its own (and
/// `host` a key of `[shell]`, `polkit` the table that holds `agent`,
/// `netagent` the dialog of `[network] agent` and `[bluetooth] agent`), so none
/// of them is a name of `[components]`.
pub const BUILTIN_COMPONENTS: [&str; 11] = [
    "wallpaper",
    "osd",
    "session",
    "screenshot",
    "clipboard",
    "player",
    "night_light",
    "host",
    "polkit",
    "netagent",
    "welcome",
];

// ---------------------------------------------------------------- whole ---

/// The whole of `shell.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ShellConfig {
    #[serde(deserialize_with = "super::shell_version")]
    pub version: u32,
    pub bar: BarConfig,
    pub notifications: NotificationsConfig,
    pub launcher: LauncherConfig,
    pub dock: DockConfig,
    pub lock: LockConfig,
    pub wallpaper: WallpaperConfig,
    pub osd: OsdConfig,
    pub session: SessionConfig,
    pub screenshot: ScreenshotConfig,
    pub clipboard: ClipboardConfig,
    /// The full-screen media player (`[player]`).
    pub player: PlayerConfig,
    /// The night light (`[night_light]`).
    pub night_light: NightLightConfig,
    /// The desktop widgets (`[widgets]`, `[[widgets.item]]`).
    pub widgets: super::widgets::WidgetsConfig,
    /// How the shell runs its scenes (`[shell]`).
    pub shell: HostConfig,
    /// The shell's polkit authentication agent (`[polkit]`).
    pub polkit: PolkitConfig,
    /// The shell's NetworkManager secret agent (`[network]`).
    pub network: NetworkConfig,
    /// The shell as BlueZ's pairing agent (`[bluetooth]`).
    pub bluetooth: BluetoothConfig,
    /// The count of pending updates (`[updates]`).
    pub updates: UpdatesConfig,
    /// The welcome tour on the first login (`[welcome]`).
    pub welcome: WelcomeConfig,
    /// Extra scenes the supervisor starts, by name.
    pub components: BTreeMap<ComponentName, ComponentConfig>,
    /// What loading read differently from how the file says it, for the
    /// log (`victi-config check` prints them, the shell logs them): a file
    /// of version 1 ([`ShellConfig::read_version_1`]). Not part of the file.
    #[serde(skip)]
    pub notices: Vec<String>,
}

impl Default for ShellConfig {
    fn default() -> Self {
        ShellConfig {
            version: crate::SHELL_VERSION,
            bar: BarConfig::default(),
            notifications: NotificationsConfig::default(),
            launcher: LauncherConfig::default(),
            dock: DockConfig::default(),
            lock: LockConfig::default(),
            wallpaper: WallpaperConfig::default(),
            osd: OsdConfig::default(),
            session: SessionConfig::default(),
            screenshot: ScreenshotConfig::default(),
            clipboard: ClipboardConfig::default(),
            player: PlayerConfig::default(),
            night_light: NightLightConfig::default(),
            widgets: super::widgets::WidgetsConfig::default(),
            shell: HostConfig::default(),
            polkit: PolkitConfig::default(),
            network: NetworkConfig::default(),
            bluetooth: BluetoothConfig::default(),
            updates: UpdatesConfig::default(),
            welcome: WelcomeConfig::default(),
            components: BTreeMap::new(),
            notices: Vec::new(),
        }
    }
}

/// One value a shell.toml of version 1 (VictiDE 0.2.4 and older) means
/// differently from version 2: where (`[TABLE] KEY`), what it is read as,
/// and the note that says so.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    pub table: &'static str,
    pub key: &'static str,
    pub value: toml::Value,
    pub note: String,
}

/// The bar's whole height in a version-1 file when it was the default (and
/// 0.2.4's Settings and copies of its defaults wrote it out).
pub const OLD_BAR_HEIGHT: i64 = 40;
/// The dock's icon size and magnification that were the defaults then.
pub const OLD_DOCK_ICON_SIZE: i64 = 48;
pub const OLD_DOCK_MAGNIFICATION: f64 = 1.6;

/// What a shell.toml of version 1 (`table`, the file as written) means in
/// version 2, value by value:
///
/// - `[bar] height` was the bar's whole height; it is now the islands'
///   (the bar keeps them and 8 px either side). The old default, 40, is
///   read as the new default, 30 (a 46 px bar): it was not chosen, only
///   written out. Any other value keeps the bar as tall as it was: the
///   islands are 16 px lower (at least 16; the shell makes them taller
///   when the font needs it).
/// - `[dock] icon_size = 48` and `magnification = 1.6`, the old defaults
///   written out, are read as the new ones, 44 and 1.4.
///
/// Empty for a file of version 2 or without a version (read as written).
pub fn version_1_readings(table: &toml::Table) -> Vec<Reading> {
    let mut out = Vec::new();
    if table.get("version").and_then(toml::Value::as_integer) != Some(1) {
        return out;
    }
    let get = |t: &str, k: &str| table.get(t).and_then(|v| v.get(k));
    if let Some(h) = get("bar", "height").and_then(toml::Value::as_integer) {
        let gaps = 2 * i64::from(BAR_GAP);
        let (islands, why) = if h == OLD_BAR_HEIGHT {
            (
                30,
                format!("the default then; read as the new default, 30 (a {} px bar)", 30 + gaps),
            )
        } else {
            let i = (h - gaps).max(16);
            (i, format!("read as {i}, so the bar is {} px tall as before", i + gaps))
        };
        out.push(Reading {
            table: "bar",
            key: "height",
            value: toml::Value::Integer(islands),
            note: format!(
                "[bar] height = {h}: a file of version 1 (VictiDE 0.2.4 and older), where it was the bar's whole height ({h} px); it is now the height of the bar's islands, which keep {gap} px from the edge either side: {why}. Settings writes the file as version 2 at its next change (or write version = 2 and height = {islands} yourself)",
                gap = BAR_GAP,
            ),
        });
    }
    if get("dock", "icon_size").and_then(toml::Value::as_integer) == Some(OLD_DOCK_ICON_SIZE) {
        out.push(Reading {
            table: "dock",
            key: "icon_size",
            value: toml::Value::Integer(44),
            note: format!("[dock] icon_size = {OLD_DOCK_ICON_SIZE}: the default of version 1 written out; read as the new default, 44"),
        });
    }
    let magnification =
        get("dock", "magnification").and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64)));
    if magnification.is_some_and(|m| (m - OLD_DOCK_MAGNIFICATION).abs() < 1e-9) {
        out.push(Reading {
            table: "dock",
            key: "magnification",
            value: toml::Value::Float(1.4),
            note: format!("[dock] magnification = {OLD_DOCK_MAGNIFICATION}: the default of version 1 written out; read as the new default, 1.4"),
        });
    }
    out
}

/// The bar's islands keep this far from the edge, either side (the bar's
/// room is the islands' height and twice this).
pub const BAR_GAP: u32 = 8;

impl ShellConfig {
    /// Reads the file as it was meant when it was written (`table`, the
    /// file as written): a file of version 1 by [`version_1_readings`],
    /// each reading a line of [`ShellConfig::notices`].
    pub fn resolve(&mut self, table: &toml::Table) {
        for r in version_1_readings(table) {
            match (r.table, r.key) {
                ("bar", "height") => {
                    self.bar.height = r
                        .value
                        .as_integer()
                        .and_then(|v| u32::try_from(v).ok())
                        .unwrap_or(self.bar.height)
                }
                ("dock", "icon_size") => {
                    self.dock.icon_size = r
                        .value
                        .as_integer()
                        .and_then(|v| u32::try_from(v).ok())
                        .unwrap_or(self.dock.icon_size)
                }
                ("dock", "magnification") => {
                    self.dock.magnification = r.value.as_float().unwrap_or(self.dock.magnification)
                }
                _ => {}
            }
            self.notices.push(r.note);
        }
    }

    /// Checks that cannot be expressed per field. Returns the message and the
    /// byte offset in `source` to report it at.
    pub(crate) fn validate(&self, source: &str) -> Result<(), (String, usize)> {
        self.validate_features(source)?;
        self.widgets.validate(source)?;
        let lists = [
            &self.bar.modules_left,
            &self.bar.modules_center,
            &self.bar.modules_right,
        ];
        let mut seen: Vec<BarModule> = Vec::new();
        for m in lists.into_iter().flatten() {
            if seen.contains(m) {
                // Where the name is written in the file, in file order.
                let quoted = format!("\"{m}\"");
                let mut at = Vec::new();
                let mut pos = 0;
                for line in source.split_inclusive('\n') {
                    if line.trim_start().starts_with("modules_") {
                        at.extend(line.match_indices(&quoted).map(|(i, _)| pos + i));
                    }
                    pos += line.len();
                }
                return Err(match at.as_slice() {
                    [_, second, ..] => (format!("bar module \"{m}\" is listed more than once"), *second),
                    // The other place is a side the file leaves at its default.
                    [only] => (
                        format!(
                            "bar module \"{m}\" is also in a side this file does not set, which keeps its default; set that side too (an empty list is allowed)"
                        ),
                        *only,
                    ),
                    [] => (format!("bar module \"{m}\" is listed more than once"), 0),
                });
            }
            seen.push(*m);
        }
        Ok(())
    }
}

/// The byte offset of the first line of `source` that starts with `prefix`
/// (after spaces), else of the first `fallback`, else 0.
fn offset_of(source: &str, prefix: &str, fallback: &str) -> usize {
    super::line_offsets(source, prefix)
        .first()
        .copied()
        .or_else(|| source.find(fallback))
        .unwrap_or(0)
}

impl ShellConfig {
    /// The rules of the wallpaper and of the names of `[components]`.
    fn validate_features(&self, source: &str) -> Result<(), (String, usize)> {
        for name in self.components.keys() {
            if BUILTIN_COMPONENTS.contains(&name.as_str()) {
                let at = super::line_offsets(source, name.as_str())
                    .into_iter()
                    .find(|&i| source[i + name.as_str().len()..].trim_start().starts_with('='))
                    .unwrap_or(0);
                let how = if name.as_str() == "host" {
                    "[shell] host = false".to_owned()
                } else if name.as_str() == "polkit" {
                    "[polkit] agent = false".to_owned()
                } else if name.as_str() == "welcome" {
                    "[welcome] show = false".to_owned()
                } else if name.as_str() == "netagent" {
                    "[network] agent = false and [bluetooth] agent = false".to_owned()
                } else {
                    format!("[{name}] enabled = false")
                };
                return Err((
                    format!(
                        "\"{name}\" is a built-in feature of the shell, not a component to start (to turn it off use {how})"
                    ),
                    at,
                ));
            }
        }
        let w = &self.wallpaper;
        if w.mode == WallpaperMode::Picture && w.path.trim().is_empty() {
            return Err((
                "wallpaper: mode = \"picture\" needs a path".to_owned(),
                offset_of(source, "[wallpaper]", "mode"),
            ));
        }
        for (name, o) in &w.outputs {
            let header = format!("[wallpaper.outputs.{name}");
            let header_quoted = format!("[wallpaper.outputs.\"{name}\"");
            let at = super::line_offsets(source, &header)
                .into_iter()
                .chain(super::line_offsets(source, &header_quoted))
                // The inline form: `DP-1 = { ... }` under `[wallpaper.outputs]`.
                .chain(super::line_offsets(source, &format!("{name} =")))
                .chain(super::line_offsets(source, &format!("\"{name}\" =")))
                .next()
                .or_else(|| source.find(&format!("\"{name}\"")))
                .unwrap_or(0);
            if name.trim().is_empty() {
                return Err((
                    "wallpaper: an output needs a name (its connector, such as DP-1)".to_owned(),
                    at,
                ));
            }
            if o.mode == WallpaperMode::Picture && o.path.trim().is_empty() {
                return Err((
                    format!("wallpaper: output \"{name}\" has mode = \"picture\" and needs a path"),
                    at,
                ));
            }
        }
        let n = &self.night_light;
        if n.schedule == NightLightSchedule::Times && n.from == n.to {
            return Err((
                format!(
                    "night_light: from and to are both \"{}\"; they must differ (schedule = \"manual\" keeps it on all day)",
                    n.from
                ),
                offset_of(source, "[night_light]", "night_light"),
            ));
        }
        Ok(())
    }
}
