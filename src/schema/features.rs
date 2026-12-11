//! `shell.toml`: the features of the shell that are not its bar: the
//! wallpaper, the on-screen display, the session menu, the screenshot tool,
//! the clipboard history, and how the shell runs its scenes.

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use serde::de::{self, Deserializer};
use serde::{Deserialize, Serialize, Serializer};

use super::shared::Color;

// ------------------------------------------------------------ wallpaper ---

/// What a wallpaper shows.
///
/// `Default` is what a file that does not say `mode` gets: the picture
/// VictiDE ships as its wallpaper, which the shell finds where it is
/// installed (`PREFIX/share/victi/wallpapers/`) or in its checkout; no path
/// is written in any file for it. A file that says `mode = "generated"`
/// keeps the gradient.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WallpaperMode {
    /// The shipped default picture (Tide), fitted as `fit` says. Where the
    /// shell cannot find it, the shell's own gradient instead.
    #[default]
    Default,
    /// The shell's own: a soft gradient in the accent's family.
    Generated,
    /// A picture (`path`), fitted as `fit` says.
    Picture,
    /// A plain colour (`color`).
    Color,
}

/// How a picture fills an output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WallpaperFit {
    /// The whole output, the picture cut to its shape.
    #[default]
    Cover,
    /// The whole picture, on `background` where it does not reach.
    Contain,
    /// At its own pixels, in the middle.
    Center,
    /// At its own pixels, repeated.
    Tile,
}

/// A colour, or `""` for none.
fn colour_or_empty<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Color>, D::Error> {
    let v = String::deserialize(d)?;
    if v.is_empty() {
        Ok(None)
    } else {
        v.parse().map(Some).map_err(de::Error::custom)
    }
}

fn colour_or_empty_out<S: Serializer>(c: &Option<Color>, s: S) -> Result<S::Ok, S::Error> {
    match c {
        Some(c) => s.collect_str(c),
        None => s.serialize_str(""),
    }
}

fn default_wallpaper_colour() -> Color {
    Color::rgb(0x1e, 0x21, 0x27)
}

/// What one output (or all of them) shows: the keys of `[wallpaper]` and of
/// each `[wallpaper.outputs.NAME]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WallpaperOutput {
    pub mode: WallpaperMode,
    /// The picture, for `mode = "picture"`. A leading `~` is the home
    /// directory. Not checked here: a picture that is missing or cannot be
    /// read is the shell's to report when it shows it.
    pub path: String,
    pub fit: WallpaperFit,
    /// The colour of `mode = "color"`.
    pub color: Color,
    /// What lies round a contained or centred picture; `""`: the picture's
    /// own mean colour, darkened.
    #[serde(deserialize_with = "colour_or_empty", serialize_with = "colour_or_empty_out")]
    pub background: Option<Color>,
}

impl Default for WallpaperOutput {
    fn default() -> Self {
        WallpaperOutput {
            mode: WallpaperMode::Default,
            path: String::new(),
            fit: WallpaperFit::Cover,
            color: default_wallpaper_colour(),
            background: None,
        }
    }
}

/// The `[wallpaper]` table: the choice for every output, and the ones outputs
/// make for themselves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WallpaperConfig {
    pub enabled: bool,
    pub mode: WallpaperMode,
    /// The picture, for `mode = "picture"`; see [`WallpaperOutput::path`].
    pub path: String,
    pub fit: WallpaperFit,
    /// The colour of `mode = "color"`.
    pub color: Color,
    /// What lies round a contained or centred picture; `""`: its mean colour.
    #[serde(deserialize_with = "colour_or_empty", serialize_with = "colour_or_empty_out")]
    pub background: Option<Color>,
    /// One picture laid across the rectangle of every output (the outputs
    /// that have no choice of their own), each showing its part.
    pub span: bool,
    /// The wallpaper shown on the login screen (victi-greeter) and the lock
    /// too: the session publishes a smaller copy of it (or the name of
    /// VictiDE's own, or the colour) where the login screen can read it.
    /// It is then seen before anyone logs in; `false` keeps it to the desktop.
    pub login_screen: bool,
    /// An output's own choice, by its connector name (`[wallpaper.outputs.DP-1]`):
    /// the same keys as above except `enabled` and `span`; keys it leaves out
    /// take the defaults, not this table's values.
    pub outputs: BTreeMap<String, WallpaperOutput>,
}

impl Default for WallpaperConfig {
    fn default() -> Self {
        let d = WallpaperOutput::default();
        WallpaperConfig {
            enabled: true,
            mode: d.mode,
            path: d.path,
            fit: d.fit,
            color: d.color,
            background: d.background,
            span: false,
            login_screen: true,
            outputs: BTreeMap::new(),
        }
    }
}

impl WallpaperConfig {
    /// The choice made for every output.
    pub fn choice(&self) -> WallpaperOutput {
        WallpaperOutput {
            mode: self.mode,
            path: self.path.clone(),
            fit: self.fit,
            color: self.color,
            background: self.background,
        }
    }

    /// The choice for the output with this connector name: its own, else the
    /// common one.
    pub fn choice_for(&self, output: &str) -> WallpaperOutput {
        self.outputs.get(output).cloned().unwrap_or_else(|| self.choice())
    }
}

// ------------------------------------------------------------------ osd ---

fn osd_timeout<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    super::ranged_int(d, "timeout_ms", 100, 60_000)
}

fn osd_step<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    super::ranged_int(d, "step", 1, 25)
}

/// The `[osd]` table: the on-screen display of the volume, the backlight and
/// the keyboard's state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OsdConfig {
    pub enabled: bool,
    /// How long it stays after the last change, in milliseconds, 100 to 60000.
    #[serde(deserialize_with = "osd_timeout")]
    pub timeout_ms: u32,
    /// Per cent a volume or brightness key moves, 1 to 25.
    #[serde(deserialize_with = "osd_step")]
    pub step: u32,
}

impl Default for OsdConfig {
    fn default() -> Self {
        OsdConfig {
            enabled: true,
            timeout_ms: 1600,
            step: 5,
        }
    }
}

// -------------------------------------------------------------- session ---

/// What the session menu can do. The words are the ones of
/// `victi-shell msg session ACTION`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SessionAction {
    Lock,
    Logout,
    Suspend,
    Hibernate,
    Reboot,
    Poweroff,
}

impl SessionAction {
    /// Every action, in the order the menu shows them.
    pub const ALL: [SessionAction; 6] = [
        SessionAction::Lock,
        SessionAction::Logout,
        SessionAction::Suspend,
        SessionAction::Hibernate,
        SessionAction::Reboot,
        SessionAction::Poweroff,
    ];

    /// The name used in the file.
    pub const fn name(self) -> &'static str {
        match self {
            SessionAction::Lock => "lock",
            SessionAction::Logout => "logout",
            SessionAction::Suspend => "suspend",
            SessionAction::Hibernate => "hibernate",
            SessionAction::Reboot => "reboot",
            SessionAction::Poweroff => "poweroff",
        }
    }
}

impl FromStr for SessionAction {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        SessionAction::ALL.into_iter().find(|a| a.name() == s).ok_or_else(|| {
            let known: Vec<&str> = SessionAction::ALL.iter().map(|a| a.name()).collect();
            format!("unknown session action \"{s}\" (known: {})", known.join(", "))
        })
    }
}

impl fmt::Display for SessionAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl Serialize for SessionAction {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.name())
    }
}

impl<'de> Deserialize<'de> for SessionAction {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?.parse().map_err(de::Error::custom)
    }
}

fn countdown<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    super::ranged_int(d, "countdown", 1, 300)
}

fn lock_command<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    let v = Vec::<String>::deserialize(d)?;
    if v.first().is_none_or(|p| p.trim().is_empty()) {
        Err(de::Error::custom("lock_command needs a non-empty command"))
    } else {
        Ok(v)
    }
}

fn session_actions<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<SessionAction>, D::Error> {
    let v = Vec::<SessionAction>::deserialize(d)?;
    if v.is_empty() {
        return Err(de::Error::custom(
            "actions must not be an empty list (turn the menu off with enabled = false)",
        ));
    }
    for (i, a) in v.iter().enumerate() {
        if v[..i].contains(a) {
            return Err(de::Error::custom(format!(
                "session action \"{a}\" is listed more than once"
            )));
        }
    }
    Ok(v)
}

/// The `[session]` table: the menu with lock, log out, suspend and the rest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SessionConfig {
    pub enabled: bool,
    /// Seconds before log out, restart and power off go ahead on their own, 1 to 300.
    #[serde(deserialize_with = "countdown")]
    pub countdown: u32,
    /// The program and its arguments that lock the screen.
    #[serde(deserialize_with = "lock_command")]
    pub lock_command: Vec<String>,
    /// The actions offered: the others are dimmed (hibernate is left out) and
    /// refused when asked for with `victi-shell msg session ACTION`.
    #[serde(deserialize_with = "session_actions")]
    pub actions: Vec<SessionAction>,
}

impl Default for SessionConfig {
    fn default() -> Self {
        SessionConfig {
            enabled: true,
            countdown: 10,
            lock_command: vec!["victi-lock".to_owned()],
            actions: SessionAction::ALL.to_vec(),
        }
    }
}

impl SessionConfig {
    /// Whether the menu offers `action`.
    pub fn offers(&self, action: SessionAction) -> bool {
        self.actions.contains(&action)
    }
}

// ----------------------------------------------------------- screenshot ---

/// Checks a file name pattern: a strftime string for a PNG file's name.
fn check_file_name(s: &str) -> Result<(), String> {
    super::shell::check_strftime(s).map_err(|e| e.replace("format", "file_name"))?;
    if s.contains('/') || s.contains('\0') {
        return Err(format!("file_name is a file name, not a path: no \"/\" in \"{s}\""));
    }
    if !s.to_ascii_lowercase().ends_with(".png") {
        return Err(format!(
            "file_name must end in \".png\" (screenshots are PNG files), found \"{s}\""
        ));
    }
    Ok(())
}

fn file_name<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let v = String::deserialize(d)?;
    check_file_name(&v).map(|()| v).map_err(de::Error::custom)
}

/// The `[screenshot]` table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ScreenshotConfig {
    pub enabled: bool,
    /// Where pictures are saved; a leading `~` is the home directory and a
    /// relative name lies under it. `""`:
    /// `$XDG_PICTURES_DIR/Screenshots`, else the pictures folder of
    /// `user-dirs.dirs`, else `~/Pictures/Screenshots`. Created when needed.
    pub folder: String,
    /// The file name, as a strftime string in local time, ending in `.png`
    /// (`-2`, `-3` … is added before it when the name is taken).
    #[serde(deserialize_with = "file_name")]
    pub file_name: String,
    /// Put the picture on the clipboard.
    pub copy: bool,
    /// Say with a notification that it is saved (a failure is always said).
    pub notify: bool,
}

impl Default for ScreenshotConfig {
    fn default() -> Self {
        ScreenshotConfig {
            enabled: true,
            folder: String::new(),
            file_name: "Screenshot_%Y-%m-%d_%H-%M-%S.png".to_owned(),
            copy: true,
            notify: true,
        }
    }
}

// ------------------------------------------------------------ clipboard ---

fn max_entries<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    super::ranged_int(d, "max_entries", 1, 1000)
}

fn max_bytes<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    super::ranged_int(d, "max_bytes", 1 << 20, 1 << 30)
}

/// The `[clipboard]` table: the history of what was copied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClipboardConfig {
    pub enabled: bool,
    /// Entries kept, 1 to 1000; the oldest go first.
    #[serde(deserialize_with = "max_entries")]
    pub max_entries: u32,
    /// All entries together, in bytes, 1 MiB to 1 GiB.
    #[serde(deserialize_with = "max_bytes")]
    pub max_bytes: u32,
    /// Forget the history when the session locks.
    pub clear_on_lock: bool,
    /// Keep pictures too; off keeps text only.
    pub keep_pictures: bool,
}

impl Default for ClipboardConfig {
    fn default() -> Self {
        ClipboardConfig {
            enabled: true,
            max_entries: 50,
            max_bytes: 64 << 20,
            clear_on_lock: true,
            keep_pictures: true,
        }
    }
}

// --------------------------------------------------------------- player ---

fn bands<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    super::ranged_int(d, "bands", 8, 48)
}

/// The `[player]` table: the full-screen media player
/// (`victi-shell msg player toggle`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PlayerConfig {
    pub enabled: bool,
    /// Synced lyrics from lrclib.net. Off by default: with it on, the
    /// artist, title, album and length of what plays are sent there (nothing
    /// else), and nothing is asked while it is off.
    pub lyrics: bool,
    /// The spectrum of what plays along the bottom edge.
    pub spectrum: bool,
    /// How many bands the spectrum has, 8 to 48.
    #[serde(deserialize_with = "bands")]
    pub bands: u32,
}

impl Default for PlayerConfig {
    fn default() -> Self {
        PlayerConfig {
            enabled: true,
            lyrics: false,
            spectrum: true,
            bands: 24,
        }
    }
}

// ---------------------------------------------------------- night light ---

/// A time of day on the local clock, written `"HH:MM"` (24 hours; `"7:00"`
/// is read too).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimeOfDay {
    hour: u8,
    minute: u8,
}

impl TimeOfDay {
    /// `None` past 23:59.
    pub const fn new(hour: u8, minute: u8) -> Option<TimeOfDay> {
        if hour < 24 && minute < 60 {
            Some(TimeOfDay { hour, minute })
        } else {
            None
        }
    }

    pub const fn hour(self) -> u8 {
        self.hour
    }

    pub const fn minute(self) -> u8 {
        self.minute
    }

    /// Minutes since midnight, 0 to 1439.
    pub const fn minutes(self) -> u32 {
        self.hour as u32 * 60 + self.minute as u32
    }
}

impl FromStr for TimeOfDay {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        let bad = || format!("a time of day is \"HH:MM\" from \"00:00\" to \"23:59\", found \"{s}\"");
        let (h, m) = s.split_once(':').ok_or_else(bad)?;
        let digits = |t: &str, most: usize| !t.is_empty() && t.len() <= most && t.bytes().all(|b| b.is_ascii_digit());
        if !digits(h, 2) || !digits(m, 2) || m.len() != 2 {
            return Err(bad());
        }
        let (h, m) = (h.parse::<u8>().map_err(|_| bad())?, m.parse::<u8>().map_err(|_| bad())?);
        TimeOfDay::new(h, m).ok_or_else(bad)
    }
}

impl fmt::Display for TimeOfDay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}", self.hour, self.minute)
    }
}

impl Serialize for TimeOfDay {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for TimeOfDay {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?.parse().map_err(de::Error::custom)
    }
}

/// When the night light is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NightLightSchedule {
    /// Always, while `enabled` (the bar's switch and `victi-shell msg
    /// night-light` turn it off for the session).
    Manual,
    /// From `from` to `to` every day, local time, fading over `transition`.
    #[default]
    Times,
}

/// The temperatures `[night_light] temperature` may take, in kelvin. 6500 K
/// is the screen's own white (no tint).
pub const NIGHT_LIGHT_KELVIN: (u32, u32) = (2500, 6500);

fn night_temperature<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    super::ranged_int(d, "temperature", NIGHT_LIGHT_KELVIN.0, NIGHT_LIGHT_KELVIN.1)
}

fn night_transition<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    super::ranged_int(d, "transition", 0, 120)
}

/// The `[night_light]` table: a warmer screen at night, through the
/// compositor's gamma ramps (`wlr-gamma-control`), applied by victi-shell.
/// No location or sunset times: the schedule is two times of day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NightLightConfig {
    pub enabled: bool,
    /// The colour temperature at night, in kelvin, 2500 to 6500.
    #[serde(deserialize_with = "night_temperature")]
    pub temperature: u32,
    pub schedule: NightLightSchedule,
    /// When the evening fade begins, for `schedule = "times"`.
    pub from: TimeOfDay,
    /// When the morning fade begins, for `schedule = "times"`.
    pub to: TimeOfDay,
    /// How long each fade lasts, in minutes, 0 to 120; 0 changes at once.
    #[serde(deserialize_with = "night_transition")]
    pub transition: u32,
}

impl Default for NightLightConfig {
    fn default() -> Self {
        NightLightConfig {
            enabled: false,
            temperature: 4000,
            schedule: NightLightSchedule::Times,
            from: TimeOfDay { hour: 21, minute: 0 },
            to: TimeOfDay { hour: 7, minute: 0 },
            transition: 20,
        }
    }
}

// ----------------------------------------------------------------- host ---

/// The `[shell]` table: how the shell runs its scenes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HostConfig {
    /// Run the scenes inside shared `scaena host` processes (two); false: a
    /// process for each scene.
    pub host: bool,
}

impl Default for HostConfig {
    fn default() -> Self {
        HostConfig { host: true }
    }
}

// --------------------------------------------------------------- polkit ---

/// The `[polkit]` table: the shell's own polkit authentication agent, the
/// dialog that asks for a password when a program wants to do something as
/// another user (victi-shell `polkit/`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PolkitConfig {
    /// Be the session's agent. false: the shell runs none, and another
    /// agent (polkit-gnome, polkit-kde-agent) may be started instead.
    pub agent: bool,
}

impl Default for PolkitConfig {
    fn default() -> Self {
        PolkitConfig { agent: true }
    }
}

// -------------------------------------------------------------- welcome ---

/// The `[welcome]` table: the welcome tour, the short introduction the shell
/// shows a person on their first login (victi-shell `welcome/`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WelcomeConfig {
    /// Show the tour by itself on the first login (once: it is not shown
    /// again after it was finished or skipped). false: never by itself, for
    /// a machine set up for someone who needs no introduction; it can still
    /// be opened from the launcher, Settings or `victi-shell msg welcome`.
    pub show: bool,
}

impl Default for WelcomeConfig {
    fn default() -> Self {
        WelcomeConfig { show: true }
    }
}

// -------------------------------------------------- network, bluetooth ---

/// The `[network]` table: the shell's NetworkManager secret agent, the
/// dialog that asks for a Wi-Fi or VPN password when a network is joined
/// (victi-shell `netagent/`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NetworkConfig {
    /// Be the session's secret agent. It stays out of the way while another
    /// one runs (nm-applet), and takes over when that one goes. false: the
    /// shell asks for no network password (another agent may be started).
    pub agent: bool,
}

impl Default for NetworkConfig {
    fn default() -> Self {
        NetworkConfig { agent: true }
    }
}

/// The `[bluetooth]` table: the shell as BlueZ's default pairing agent, the
/// dialog that shows a device's code or asks for its PIN when it pairs by
/// itself or wants a service (victi-shell `netagent/`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BluetoothConfig {
    /// Be BlueZ's default agent. It stays out of the way while another one
    /// runs (blueman-applet), and takes over when that one goes.
    pub agent: bool,
}

impl Default for BluetoothConfig {
    fn default() -> Self {
        BluetoothConfig { agent: true }
    }
}

// -------------------------------------------------------------- updates ---

fn updates_interval<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    super::ranged_int(d, "interval", 1, 168)
}

fn updates_command<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    let v = Vec::<String>::deserialize(d)?;
    if v.first().is_none_or(|p| p.trim().is_empty()) {
        Err(de::Error::custom("command needs a non-empty command"))
    } else {
        Ok(v)
    }
}

fn updates_action<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    let v = Vec::<String>::deserialize(d)?;
    if v.first().is_none_or(|p| p.trim().is_empty()) {
        Err(de::Error::custom("action needs a non-empty command"))
    } else {
        Ok(v)
    }
}

/// The `[updates]` table: a count of the system's pending updates in the
/// bar, and a way to a terminal that installs them. Nothing is installed by
/// the shell itself, and nothing runs as root: `action` is what "Update…"
/// starts, in a terminal, where the person types their password.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UpdatesConfig {
    /// Look for updates. Off by default: the default `command`
    /// (pacman-contrib's `checkupdates`) downloads the package databases
    /// into a copy of its own, which is a request to the mirrors.
    pub check: bool,
    /// Hours between two looks, 1 to 168.
    #[serde(deserialize_with = "updates_interval")]
    pub interval: u32,
    /// What counts the updates: a program and its arguments that prints a
    /// line for each (`name old -> new`, or the name first), and exits 0
    /// with them, 2 without (checkupdates), or 0 with no line.
    #[serde(deserialize_with = "updates_command")]
    pub command: Vec<String>,
    /// A second count, for packages of the AUR (an AUR helper's, such as
    /// `["paru", "-Qua"]`); empty: none.
    pub aur_command: Vec<String>,
    /// What "Update…" runs: by default the default terminal with
    /// `sudo pacman -Syu` in it, held open once it ends until a key is
    /// pressed, on its exit status (`victi-shell hold`).
    #[serde(deserialize_with = "updates_action")]
    pub action: Vec<String>,
}

impl Default for UpdatesConfig {
    fn default() -> Self {
        UpdatesConfig {
            check: false,
            interval: 6,
            command: vec!["checkupdates".to_owned()],
            aur_command: Vec::new(),
            action: [
                "victi-shell",
                "terminal",
                "--",
                "victi-shell",
                "hold",
                "--",
                "sudo",
                "pacman",
                "-Syu",
            ]
            .map(str::to_owned)
            .to_vec(),
        }
    }
}
