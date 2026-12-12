//! The catalogue: every key a page shows as a plain control, with its file,
//! its path, its control, its range (victi-config's own) and its words.
//!
//! A plain setting needs nothing but its entry here: its value is read from
//! what victi-config made of the file, its default from the type's
//! `Default`, and a change is a generic set. Keys with structure (keyboard
//! layouts, outputs, bindings, rules, bar modules) are the pages' own and
//! are listed in [`STRUCTURED`]; `coverage` checks that the two lists
//! together cover the schema.

use super::store::Kind;

/// The pages, in the order of the sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Page {
    Appearance,
    Displays,
    Keyboard,
    Pointer,
    Windows,
    Shortcuts,
    Rules,
    Bar,
    Capture,
    /// The desktop widgets (`[widgets]` of shell.toml).
    Widgets,
    /// The programs that open links, files and folders (mimeapps.list,
    /// xdg-terminals.list).
    DefaultApps,
    Lock,
    Privacy,
    /// Plugins: installed, turned on, approved, their options
    /// (victi-session's docs/plugins.md).
    Plugins,
    Advanced,
    About,
    /// Wi-Fi, wired, VPN, airplane mode (NetworkManager).
    Network,
    /// The adapter and its devices (BlueZ).
    Bluetooth,
}

impl Page {
    pub const ALL: [Page; 18] = [
        Page::Appearance,
        Page::Displays,
        Page::Network,
        Page::Bluetooth,
        Page::Keyboard,
        Page::Pointer,
        Page::Windows,
        Page::Shortcuts,
        Page::Rules,
        Page::Bar,
        Page::Capture,
        Page::Widgets,
        Page::DefaultApps,
        Page::Lock,
        Page::Privacy,
        Page::Plugins,
        Page::Advanced,
        Page::About,
    ];

    /// The name on the command line (`--page displays`) and in the scene.
    pub fn id(self) -> &'static str {
        match self {
            Page::Appearance => "appearance",
            Page::Displays => "displays",
            Page::Keyboard => "keyboard",
            Page::Pointer => "pointer",
            Page::Windows => "windows",
            Page::Shortcuts => "shortcuts",
            Page::Rules => "rules",
            Page::Bar => "bar",
            Page::Capture => "screenshots",
            Page::Widgets => "widgets",
            Page::DefaultApps => "default-apps",
            Page::Lock => "lock",
            Page::Privacy => "privacy",
            Page::Plugins => "plugins",
            Page::Advanced => "advanced",
            Page::About => "about",
            Page::Network => "network",
            Page::Bluetooth => "bluetooth",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Page::Appearance => "Appearance",
            Page::Displays => "Displays",
            Page::Keyboard => "Keyboard",
            Page::Pointer => "Mouse & touchpad",
            Page::Windows => "Windows",
            Page::Shortcuts => "Shortcuts",
            Page::Rules => "Window rules",
            Page::Bar => "Bar & notifications",
            Page::Capture => "Screenshots & clipboard",
            Page::Widgets => "Widgets",
            Page::DefaultApps => "Default apps",
            Page::Lock => "Lock & power",
            Page::Privacy => "Privacy",
            Page::Plugins => "Plugins",
            Page::Advanced => "Advanced",
            Page::About => "About",
            Page::Network => "Network",
            Page::Bluetooth => "Bluetooth",
        }
    }

    /// The line under the title.
    pub fn subtitle(self) -> &'static str {
        match self {
            Page::Appearance => "Colours, text and motion, for every part of the desktop",
            Page::Displays => "Arrangement, resolution, scale and rotation of the monitors",
            Page::Keyboard => "Layouts, how keys repeat, Num Lock",
            Page::Pointer => "Speed, scrolling and buttons of mice and touchpads",
            Page::Windows => "How windows are arranged, framed and focused",
            Page::Shortcuts => "Keys and pointer chords of the window manager",
            Page::Rules => "What happens to a window when it opens",
            Page::Bar => "The bar, the dock, notifications, the launcher and the player",
            Page::Capture => "Where screenshots go, and what the clipboard keeps",
            Page::Widgets => "Widgets on the desktop, and what they may ask the internet",
            Page::DefaultApps => "The programs that open links, files and folders, for every program",
            Page::Lock => "The power mode, when the screen locks, and the session menu",
            Page::Privacy => "What programs share of the screen, and may share again",
            Page::Plugins => "Additions to the shell, automations and window layouts, and what they may do",
            Page::Advanced => "Every key of every file, as TOML",
            Page::About => "Versions, graphics and the settings files",
            Page::Network => "Wi-Fi, wired connections, VPNs and airplane mode",
            Page::Bluetooth => "Devices paired with this computer, and pairing new ones",
        }
    }

    /// The file the page writes (Ctrl+E opens it).
    pub fn file(self) -> Option<Kind> {
        match self {
            Page::Appearance => Some(Kind::Victi),
            Page::Displays | Page::Keyboard | Page::Pointer => Some(Kind::Limen),
            Page::Windows | Page::Shortcuts | Page::Rules => Some(Kind::Metator),
            Page::Bar | Page::Lock | Page::Capture | Page::Widgets => Some(Kind::Shell),
            Page::Plugins => Some(Kind::Victi),
            Page::Advanced | Page::About | Page::Privacy | Page::DefaultApps | Page::Network | Page::Bluetooth => None,
        }
    }

    pub fn from_id(s: &str) -> Option<Page> {
        let s = s.trim().to_ascii_lowercase();
        Page::ALL.into_iter().find(|p| {
            p.id() == s
                || p.title().to_ascii_lowercase() == s
                || match p {
                    Page::Pointer => ["mouse", "touchpad", "mouse-touchpad"].contains(&s.as_str()),
                    Page::Bar => [
                        "notifications",
                        "launcher",
                        "bar-notifications",
                        "dock",
                        "search",
                        "files",
                        "player",
                        "media",
                    ]
                    .contains(&s.as_str()),
                    // The names of a look's own pages that VictiDE's take
                    // the place of (Vitreus: Hyprland, Niri, Keybinds, Idle,
                    // Lock Screen, Night Mode), so that a page remembered or
                    // asked for by one of them opens VictiDE's.
                    Page::Windows => ["hyprland", "niri", "compositor", "window-manager"].contains(&s.as_str()),
                    Page::Shortcuts => ["keybinds", "keybindings", "keys", "bindings", "hotkeys"].contains(&s.as_str()),
                    Page::Displays => ["nightmode", "night-mode", "night-light", "monitors"].contains(&s.as_str()),
                    Page::Lock => [
                        "power",
                        "lock-power",
                        "session",
                        "idle",
                        "lockscreen",
                        "lock-screen",
                        "greeter",
                    ]
                    .contains(&s.as_str()),
                    Page::Capture => ["screenshot", "clipboard", "capture"].contains(&s.as_str()),
                    Page::Widgets => ["desktop", "desktop-widgets", "widget", "weather"].contains(&s.as_str()),
                    Page::Privacy => ["sharing", "screencast", "screen-sharing"].contains(&s.as_str()),
                    Page::Rules => ["window-rules"].contains(&s.as_str()),
                    Page::Network => ["wifi", "wi-fi", "wireless", "wired", "vpn", "airplane"].contains(&s.as_str()),
                    Page::Bluetooth => ["bt"].contains(&s.as_str()),
                    Page::Plugins => ["plugin", "extensions", "add-ons", "addons"].contains(&s.as_str()),
                    Page::DefaultApps => {
                        ["defaults", "default-applications", "applications", "apps", "mime"].contains(&s.as_str())
                    }
                    _ => false,
                }
        })
    }
}

/// How a setting is changed.
#[derive(Debug, Clone, PartialEq)]
pub enum Ctl {
    /// A switch for a bool.
    Toggle,
    /// One of the values (as written in the file, and as shown). Up to four
    /// are a segmented control, more a menu.
    Choice(&'static [(&'static str, &'static str)]),
    /// An integer from `min` to `max` in steps of `step`, `unit` after it.
    /// `presets` are offered in a menu (value, name). On a slider when
    /// `slider` (written as an integer all the same).
    Int {
        min: i64,
        max: i64,
        step: i64,
        unit: &'static str,
        presets: &'static [(i64, &'static str)],
        slider: bool,
    },
    /// A float, shown with `decimals`, on a slider when `slider`.
    Float {
        min: f64,
        max: f64,
        step: f64,
        decimals: usize,
        unit: &'static str,
        slider: bool,
    },
    /// A line of text.
    Text { placeholder: &'static str },
    /// A list of words (a command), typed as one line.
    Words { placeholder: &'static str },
    /// A colour `#rrggbb`.
    Color,
}

/// One plain setting.
#[derive(Debug, Clone, PartialEq)]
pub struct Setting {
    /// Unique, stable: what search results and tests name.
    pub id: &'static str,
    pub kind: Kind,
    /// The key path in the file.
    pub key: &'static str,
    pub label: &'static str,
    pub desc: &'static str,
    pub ctl: Ctl,
    pub page: Page,
    pub section: &'static str,
    /// More words search finds it by.
    pub words: &'static str,
}

/// A widget's type: its name, what it is called, its switches (the option,
/// what it is, its default).
pub type WidgetType = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str, bool)],
);

/// The desktop widgets' types as victi-shell names them (its catalogue,
/// `supervisor/src/widgets.rs`), and the switches among their options:
/// (type, name, [(option, what it is, its default)]).
pub const WIDGET_TYPES: &[WidgetType] = &[
    (
        "clock",
        "Clock",
        &[("seconds", "Seconds", false), ("date", "The date", true)],
    ),
    ("analog", "Analog clock", &[("seconds", "Second hand", false)]),
    ("calendar", "Calendar", &[("monday", "Weeks from Monday", true)]),
    ("moon", "Moon", &[]),
    ("media", "Now playing", &[]),
    ("visualizer", "Visualizer", &[("mirror", "Mirrored", false)]),
    ("volume", "Volume", &[]),
    ("battery", "Battery", &[]),
    ("network", "Network", &[]),
    ("devices", "Device batteries", &[]),
    ("notifications", "Notifications", &[]),
    ("workspaces", "Workspaces", &[]),
    ("keyboard", "Keyboard layout", &[]),
    ("nightlight", "Night light", &[]),
    ("note", "Note", &[]),
    ("shortcuts", "Shortcuts", &[]),
    ("system", "System", &[]),
    ("monitor", "Monitor", &[]),
    ("netspeed", "Network speed", &[]),
    ("disks", "Disks", &[]),
    ("processes", "Top processes", &[]),
    ("weather", "Weather", &[]),
];

/// The wallpaper's kinds. "default" is VictiDE's own picture (Tide), which
/// the shell finds where it is installed: what a file without `mode` shows.
pub const WP_MODES: &[(&str, &str)] = &[
    ("default", "VictiDE picture"),
    ("generated", "Generated"),
    ("picture", "Picture"),
    ("color", "Colour"),
];
pub const WP_FITS: &[(&str, &str)] = &[
    ("cover", "Cover"),
    ("contain", "Contain"),
    ("center", "Centre"),
    ("tile", "Tile"),
];
pub const SESSION_ACTIONS: &[(&str, &str)] = &[
    ("lock", "Lock"),
    ("logout", "Log out"),
    ("suspend", "Suspend"),
    ("hibernate", "Hibernate"),
    ("reboot", "Restart"),
    ("poweroff", "Power off"),
];

/// Every layout name a file may hold, with what it is called: scrolling
/// columns (scrolling mode's, where a file names it) and tiling mode's.
pub const LAYOUTS: &[(&str, &str)] = &[
    ("columns", "Scrolling columns"),
    ("master-stack", "Master and stack"),
    ("monocle", "Monocle"),
    ("grid", "Grid"),
    ("spiral", "Spiral"),
    ("dwindle", "Dwindle"),
];

/// Tiling mode's layouts: what a person picks for new workspaces, the
/// cycle, a rule or a named workspace (scrolling columns are a mode).
pub const TILING_LAYOUTS: &[(&str, &str)] = &[
    ("master-stack", "Master and stack"),
    ("monocle", "Monocle"),
    ("grid", "Grid"),
    ("spiral", "Spiral"),
    ("dwindle", "Dwindle"),
];

/// The three modes: the value, the name, one line on what it does.
pub const MODES: &[(&str, &str, &str)] = &[
    (
        "scrolling",
        "Scrolling",
        "Windows in columns on a strip; new windows open to the right and scroll off the edge",
    ),
    (
        "tiling",
        "Tiling",
        "Windows share the screen in a layout, such as a master window beside a stack",
    ),
    (
        "stacking",
        "Stacking",
        "Free windows over each other, moved and sized by hand",
    ),
];

const ACCEL: &[(&str, &str)] = &[("adaptive", "Adaptive"), ("flat", "Flat")];

macro_rules! s {
    ($id:expr, $kind:ident, $key:expr, $label:expr, $desc:expr, $ctl:expr, $page:ident, $section:expr, $words:expr) => {
        Setting {
            id: $id,
            kind: Kind::$kind,
            key: $key,
            label: $label,
            desc: $desc,
            ctl: $ctl,
            page: Page::$page,
            section: $section,
            words: $words,
        }
    };
}

const fn int(min: i64, max: i64, step: i64, unit: &'static str) -> Ctl {
    Ctl::Int {
        min,
        max,
        step,
        unit,
        presets: &[],
        slider: false,
    }
}

/// An integer on a slider.
const fn int_slider(min: i64, max: i64, step: i64, unit: &'static str) -> Ctl {
    Ctl::Int {
        min,
        max,
        step,
        unit,
        presets: &[],
        slider: true,
    }
}

const fn float(min: f64, max: f64, step: f64, decimals: usize, unit: &'static str, slider: bool) -> Ctl {
    Ctl::Float {
        min,
        max,
        step,
        decimals,
        unit,
        slider,
    }
}

pub static SETTINGS: &[Setting] = &[
    // ── Appearance (victi.toml) ──────────────────────────────────────
    s!(
        "scheme",
        Victi,
        "appearance.scheme",
        "Style",
        "Light or dark, everywhere",
        Ctl::Choice(&[("light", "Light"), ("dark", "Dark")]),
        Appearance,
        "Colours",
        "theme dark light mode colour scheme"
    ),
    s!(
        "accent",
        Victi,
        "appearance.accent",
        "Accent colour",
        "Selections, switches and focus rings",
        Ctl::Color,
        Appearance,
        "Colours",
        "color colour highlight"
    ),
    s!(
        "font",
        Victi,
        "appearance.font",
        "Font",
        "The family every part writes with",
        Ctl::Text { placeholder: "Inter" },
        Appearance,
        "Text",
        "typeface family"
    ),
    s!(
        "font_size",
        Victi,
        "appearance.font_size",
        "Text size",
        "In points; everything grows with it",
        float(6.0, 96.0, 0.5, 1, " pt", false),
        Appearance,
        "Text",
        "font size large text bigger zoom"
    ),
    s!(
        "high_contrast",
        Victi,
        "appearance.high_contrast",
        "High contrast",
        "Opaque surfaces and full-strength text",
        Ctl::Toggle,
        Appearance,
        "Accessibility",
        "accessibility contrast opaque"
    ),
    s!(
        "reduced_motion",
        Victi,
        "appearance.reduced_motion",
        "Reduce motion",
        "Changes happen at once, nothing glides",
        Ctl::Toggle,
        Appearance,
        "Accessibility",
        "accessibility animation motion"
    ),
    s!(
        "cursor_theme",
        Limen,
        "cursor.theme",
        "Cursor theme",
        "An xcursor theme name",
        Ctl::Text { placeholder: "default" },
        Appearance,
        "Cursor",
        "pointer mouse arrow"
    ),
    s!(
        "cursor_size",
        Limen,
        "cursor.size",
        "Cursor size",
        "In logical pixels",
        int(8, 256, 2, " px"),
        Appearance,
        "Cursor",
        "pointer mouse arrow big"
    ),
    s!(
        "motion_enabled",
        Limen,
        "motion.enabled",
        "Window animations",
        "Off makes every window change instant",
        Ctl::Toggle,
        Appearance,
        "Motion",
        "animation springs"
    ),
    s!(
        "motion_stiffness",
        Limen,
        "motion.spring_stiffness",
        "Animation speed",
        "Spring stiffness: higher is snappier",
        float(10.0, 10000.0, 50.0, 0, "", true),
        Appearance,
        "Motion",
        "spring stiffness"
    ),
    s!(
        "motion_damping",
        Limen,
        "motion.damping_ratio",
        "Bounce",
        "1 settles without overshoot, less bounces",
        float(0.1, 5.0, 0.05, 2, "", true),
        Appearance,
        "Motion",
        "spring damping overshoot"
    ),
    s!(
        "motion_workspace",
        Limen,
        "motion.workspace",
        "Switching workspace",
        "How one workspace's windows give way to the next one's; at once with reduced motion",
        Ctl::Choice(&[
            ("slide", "Slide"),
            ("fade", "Fade"),
            ("none", "At once"),
            ("look", "The look's effect")
        ]),
        Appearance,
        "Motion",
        "workspace animation slide fade transition effect"
    ),
    s!(
        "fx_open",
        Limen,
        "motion.effects.open",
        "Opening",
        "How a window is drawn as it opens: the look's effect, if it has one, or VictiDE's own",
        Ctl::Choice(&[("look", "The look's"), ("builtin", "VictiDE's own")]),
        Appearance,
        "Look effects",
        "effect animation shader open"
    ),
    s!(
        "fx_close",
        Limen,
        "motion.effects.close",
        "Closing",
        "How a window is drawn as it closes: the look's effect, if it has one, or VictiDE's own",
        Ctl::Choice(&[("look", "The look's"), ("builtin", "VictiDE's own")]),
        Appearance,
        "Look effects",
        "effect animation shader close"
    ),
    s!(
        "fx_resize",
        Limen,
        "motion.effects.resize",
        "Resizing",
        "How a window is drawn as it changes size: the look's effect, if it has one, or VictiDE's own",
        Ctl::Choice(&[("look", "The look's"), ("builtin", "VictiDE's own")]),
        Appearance,
        "Look effects",
        "effect animation shader resize"
    ),
    s!(
        "fx_minimize",
        Limen,
        "motion.effects.minimize",
        "Minimising",
        "How a window is drawn as it goes to the taskbar: the look's effect, if it has one, or VictiDE's own",
        Ctl::Choice(&[("look", "The look's"), ("builtin", "VictiDE's own")]),
        Appearance,
        "Look effects",
        "effect animation shader minimize"
    ),
    s!(
        "fx_restore",
        Limen,
        "motion.effects.restore",
        "Restoring",
        "How a window is drawn as it comes back from the taskbar: the look's effect, if it has one, or VictiDE's own",
        Ctl::Choice(&[("look", "The look's"), ("builtin", "VictiDE's own")]),
        Appearance,
        "Look effects",
        "effect animation shader restore"
    ),
    s!(
        "fx_to_workspace",
        Limen,
        "motion.effects.to_workspace",
        "Moving to a workspace",
        "How a window is drawn as it goes to another workspace: the look's effect, if it has one, or VictiDE's own",
        Ctl::Choice(&[("look", "The look's"), ("builtin", "VictiDE's own")]),
        Appearance,
        "Look effects",
        "effect animation shader to workspace"
    ),
    s!(
        "fx_focus",
        Limen,
        "motion.effects.focus",
        "Focus",
        "How a window is drawn as it takes the keyboard: the look's effect, if it has one, or VictiDE's own",
        Ctl::Choice(&[("look", "The look's"), ("builtin", "VictiDE's own")]),
        Appearance,
        "Look effects",
        "effect animation shader focus"
    ),
    s!(
        "fx_lock",
        Limen,
        "motion.effects.lock",
        "Locking",
        "How the screen is drawn as it locks: the look's effect, if it has one, or VictiDE's own",
        Ctl::Choice(&[("look", "The look's"), ("builtin", "VictiDE's own")]),
        Appearance,
        "Look effects",
        "effect animation shader lock"
    ),
    s!(
        "fx_unlock",
        Limen,
        "motion.effects.unlock",
        "Unlocking",
        "How the desktop is drawn as it comes back from the lock: the look's effect, if it has one, or VictiDE's own",
        Ctl::Choice(&[("look", "The look's"), ("builtin", "VictiDE's own")]),
        Appearance,
        "Look effects",
        "effect animation shader unlock"
    ),
    s!(
        "fx_move",
        Limen,
        "motion.effects.move",
        "Dragging",
        "How a window is drawn as it is dragged: the look's effect, if it has one, or VictiDE's own",
        Ctl::Choice(&[("look", "The look's"), ("builtin", "VictiDE's own")]),
        Appearance,
        "Look effects",
        "effect animation shader move"
    ),
    s!(
        "fx_post",
        Limen,
        "motion.effects.post",
        "Whole screen",
        "How every window is drawn, all the time: the look's effect, if it has one, or VictiDE's own",
        Ctl::Choice(&[("look", "The look's"), ("builtin", "VictiDE's own")]),
        Appearance,
        "Look effects",
        "effect animation shader post"
    ),
    s!(
        "shader_open",
        Limen,
        "motion.shaders.open",
        "Opening shader",
        "A WGSL file drawing windows as they open, relative to the settings folder; empty is the built-in look",
        Ctl::Text {
            placeholder: "shaders/open.wgsl"
        },
        Appearance,
        "Animation shaders",
        "shader wgsl open animation effect"
    ),
    s!(
        "shader_close",
        Limen,
        "motion.shaders.close",
        "Closing shader",
        "A WGSL file drawing windows as they close",
        Ctl::Text {
            placeholder: "shaders/close.wgsl"
        },
        Appearance,
        "Animation shaders",
        "shader wgsl close animation effect"
    ),
    s!(
        "shader_resize",
        Limen,
        "motion.shaders.resize",
        "Resizing shader",
        "A WGSL file drawing the old and the new picture of a window that changes size",
        Ctl::Text {
            placeholder: "shaders/resize.wgsl"
        },
        Appearance,
        "Animation shaders",
        "shader wgsl resize animation effect"
    ),
    s!(
        "shader_open_duration",
        Limen,
        "motion.shaders.open_duration",
        "Opening takes",
        "How long the opening shader runs",
        int(50, 5000, 50, " ms"),
        Appearance,
        "Animation shaders",
        "shader duration open"
    ),
    s!(
        "shader_close_duration",
        Limen,
        "motion.shaders.close_duration",
        "Closing takes",
        "How long the closing shader runs",
        int(50, 5000, 50, " ms"),
        Appearance,
        "Animation shaders",
        "shader duration close"
    ),
    s!(
        "max_blur",
        Limen,
        "render.max_blur_radius",
        "Blur limit",
        "Largest blur of any glass, in pixels; unset is no limit",
        int(1, 256, 1, " px"),
        Appearance,
        "Motion",
        "glass blur performance"
    ),
    s!(
        "wp",
        Shell,
        "wallpaper.enabled",
        "Show a wallpaper",
        "Drawn by the shell behind every window",
        Ctl::Toggle,
        Appearance,
        "Wallpaper",
        "background desktop picture"
    ),
    s!(
        "wp_mode",
        Shell,
        "wallpaper.mode",
        "Wallpaper",
        "",
        Ctl::Choice(WP_MODES),
        Appearance,
        "Wallpaper",
        "background default victide tide generated picture colour"
    ),
    s!(
        "wp_path",
        Shell,
        "wallpaper.path",
        "Picture",
        "A file; ~ is your home folder",
        Ctl::Text {
            placeholder: "~/Pictures/…"
        },
        Appearance,
        "Wallpaper",
        "background image photo file"
    ),
    s!(
        "wp_fit",
        Shell,
        "wallpaper.fit",
        "Fit",
        "How the picture fills a display",
        Ctl::Choice(WP_FITS),
        Appearance,
        "Wallpaper",
        "background cover contain center tile"
    ),
    s!(
        "wp_color",
        Shell,
        "wallpaper.color",
        "Colour",
        "For a plain colour, as #rrggbb",
        Ctl::Text { placeholder: "#1e2127" },
        Appearance,
        "Wallpaper",
        "background colour"
    ),
    s!(
        "wp_background",
        Shell,
        "wallpaper.background",
        "Round the picture",
        "#rrggbb, or empty for the picture's own colour",
        Ctl::Text {
            placeholder: "the picture's colour"
        },
        Appearance,
        "Wallpaper",
        "background border colour"
    ),
    s!(
        "wp_span",
        Shell,
        "wallpaper.span",
        "One picture across all displays",
        "Each display shows its part",
        Ctl::Toggle,
        Appearance,
        "Wallpaper",
        "background span stretch"
    ),
    s!(
        "wp_login_screen",
        Shell,
        "wallpaper.login_screen",
        "On the login and lock screens",
        "Shown there too, before anyone logs in",
        Ctl::Toggle,
        Appearance,
        "Wallpaper",
        "background login greeter lock screen privacy"
    ),
    // ── Displays (limen.toml) ────────────────────────────────────────
    s!(
        "gpu",
        Limen,
        "render.gpu",
        "Graphics card",
        "Part of the card's name, or \"software\"; unset lets limen pick",
        Ctl::Text {
            placeholder: "automatic"
        },
        Displays,
        "Rendering",
        "gpu nvidia amd intel software vulkan"
    ),
    // ── Displays: the night light (shell.toml) ───────────────────────
    s!(
        "night",
        Shell,
        "night_light.enabled",
        "Night light",
        "A warmer screen in the evening, on every display; screenshots and screen sharing are not tinted",
        Ctl::Toggle,
        Displays,
        "Night light",
        "night light warm blue light filter colour color temperature evening redshift"
    ),
    s!(
        "night_temperature",
        Shell,
        "night_light.temperature",
        "Temperature",
        "Lower is warmer; 6500 K is the screen's own white",
        int_slider(2500, 6500, 100, " K"),
        Displays,
        "Night light",
        "night light colour color temperature kelvin warm"
    ),
    s!(
        "night_schedule",
        Shell,
        "night_light.schedule",
        "When",
        "Between two times every day, or always while it is on (no sunset times)",
        Ctl::Choice(&[("times", "Between two times"), ("manual", "Always")]),
        Displays,
        "Night light",
        "night light schedule manual times always"
    ),
    s!(
        "night_from",
        Shell,
        "night_light.from",
        "From",
        "HH:MM, local time: when the evening fade begins",
        Ctl::Text { placeholder: "21:00" },
        Displays,
        "Night light",
        "night light schedule start evening time from"
    ),
    s!(
        "night_to",
        Shell,
        "night_light.to",
        "To",
        "HH:MM, local time: when the morning fade begins",
        Ctl::Text { placeholder: "07:00" },
        Displays,
        "Night light",
        "night light schedule end morning time to"
    ),
    s!(
        "night_transition",
        Shell,
        "night_light.transition",
        "Fade",
        "Minutes each change takes; 0 changes at once",
        int(0, 120, 5, " min"),
        Displays,
        "Night light",
        "night light transition fade minutes"
    ),
    // ── Widgets (shell.toml) ─────────────────────────────────────────
    s!(
        "widgets",
        Shell,
        "widgets.enabled",
        "Show widgets on the desktop",
        "Off hides them all and keeps where they are; a desktop without widgets costs nothing either way",
        Ctl::Toggle,
        Widgets,
        "Desktop widgets",
        "widgets desktop clock calendar gadgets"
    ),
    s!(
        "widgets_grid",
        Shell,
        "widgets.grid",
        "Snap step",
        "A moved widget lands on this grid, and lines up with the widgets beside it",
        int(1, 64, 1, " px"),
        Widgets,
        "Desktop widgets",
        "widgets grid snap align"
    ),
    s!(
        "weather",
        Shell,
        "widgets.weather.enabled",
        "Weather from the internet",
        "The weather widget asks Open-Meteo (open-meteo.com) for the place below, every 30 minutes while it is shown; nothing is asked until this is on and a place is written",
        Ctl::Toggle,
        Widgets,
        "Internet",
        "weather internet open-meteo forecast privacy online"
    ),
    s!(
        "weather_location",
        Shell,
        "widgets.weather.location",
        "Place",
        "A town, or latitude and longitude; never found out by itself",
        Ctl::Text {
            placeholder: "Berlin, or 52.52, 13.41"
        },
        Widgets,
        "Internet",
        "weather location place city town latitude longitude"
    ),
    s!(
        "weather_units",
        Shell,
        "widgets.weather.units",
        "Units",
        "",
        Ctl::Choice(&[("metric", "°C, km/h"), ("imperial", "°F, mph")]),
        Widgets,
        "Internet",
        "weather units celsius fahrenheit metric imperial"
    ),
    // ── Keyboard (limen.toml) ────────────────────────────────────────
    s!(
        "kb_model",
        Limen,
        "input.keyboard.model",
        "Keyboard model",
        "Empty is the default model",
        Ctl::Text {
            placeholder: "default (pc105)"
        },
        Keyboard,
        "Layouts",
        "xkb model"
    ),
    s!(
        "repeat_delay",
        Limen,
        "input.keyboard.repeat_delay",
        "Repeat delay",
        "How long a key is held before it repeats",
        Ctl::Int {
            min: 100,
            max: 5000,
            step: 50,
            unit: " ms",
            presets: &[],
            slider: false
        },
        Keyboard,
        "Typing",
        "key repeat delay hold"
    ),
    s!(
        "repeat_rate",
        Limen,
        "input.keyboard.repeat_rate",
        "Repeat rate",
        "Repeats per second while a key is held",
        Ctl::Int {
            min: 1,
            max: 200,
            step: 1,
            unit: " /s",
            presets: &[],
            slider: false
        },
        Keyboard,
        "Typing",
        "key repeat speed"
    ),
    s!(
        "numlock",
        Limen,
        "input.keyboard.numlock",
        "Num Lock on at start",
        "",
        Ctl::Toggle,
        Keyboard,
        "Typing",
        "numlock number pad keypad"
    ),
    // ── Mouse & touchpad (limen.toml) ────────────────────────────────
    s!(
        "ptr_speed",
        Limen,
        "input.pointer.accel_speed",
        "Speed",
        "",
        float(-1.0, 1.0, 0.05, 2, "", true),
        Pointer,
        "Mouse",
        "pointer speed sensitivity acceleration"
    ),
    s!(
        "ptr_profile",
        Limen,
        "input.pointer.accel_profile",
        "Acceleration",
        "Adaptive speeds up with the hand",
        Ctl::Choice(ACCEL),
        Pointer,
        "Mouse",
        "acceleration profile flat"
    ),
    s!(
        "ptr_natural",
        Limen,
        "input.pointer.natural_scroll",
        "Natural scrolling",
        "Content follows the wheel",
        Ctl::Toggle,
        Pointer,
        "Mouse",
        "scroll direction reverse"
    ),
    s!(
        "ptr_left",
        Limen,
        "input.pointer.left_handed",
        "Left-handed",
        "Swap the primary and secondary buttons",
        Ctl::Toggle,
        Pointer,
        "Mouse",
        "buttons swap"
    ),
    s!(
        "ptr_scroll",
        Limen,
        "input.pointer.scroll_factor",
        "Scroll speed",
        "Multiplier on scroll distance",
        float(0.1, 10.0, 0.1, 1, "×", true),
        Pointer,
        "Mouse",
        "wheel scroll factor"
    ),
    s!(
        "tp_speed",
        Limen,
        "input.touchpad.accel_speed",
        "Speed",
        "",
        float(-1.0, 1.0, 0.05, 2, "", true),
        Pointer,
        "Touchpad",
        "touchpad speed sensitivity"
    ),
    s!(
        "tp_profile",
        Limen,
        "input.touchpad.accel_profile",
        "Acceleration",
        "",
        Ctl::Choice(ACCEL),
        Pointer,
        "Touchpad",
        "touchpad acceleration"
    ),
    s!(
        "tp_natural",
        Limen,
        "input.touchpad.natural_scroll",
        "Natural scrolling",
        "Content follows the fingers",
        Ctl::Toggle,
        Pointer,
        "Touchpad",
        "touchpad scroll direction"
    ),
    s!(
        "tp_left",
        Limen,
        "input.touchpad.left_handed",
        "Left-handed",
        "",
        Ctl::Toggle,
        Pointer,
        "Touchpad",
        "touchpad buttons"
    ),
    s!(
        "tp_scroll",
        Limen,
        "input.touchpad.scroll_factor",
        "Scroll speed",
        "",
        float(0.1, 10.0, 0.1, 1, "×", true),
        Pointer,
        "Touchpad",
        "touchpad scroll factor"
    ),
    s!(
        "tp_tap",
        Limen,
        "input.touchpad.tap",
        "Tap to click",
        "",
        Ctl::Toggle,
        Pointer,
        "Touchpad",
        "touchpad tap click"
    ),
    s!(
        "tp_drag",
        Limen,
        "input.touchpad.tap_drag",
        "Tap and drag",
        "Tap, then tap again and drag",
        Ctl::Toggle,
        Pointer,
        "Touchpad",
        "touchpad drag"
    ),
    s!(
        "tp_dwt",
        Limen,
        "input.touchpad.disable_while_typing",
        "Ignore while typing",
        "",
        Ctl::Toggle,
        Pointer,
        "Touchpad",
        "touchpad palm typing disable"
    ),
    s!(
        "tp_click",
        Limen,
        "input.touchpad.click_method",
        "Click with",
        "The bottom corners, or the number of fingers",
        Ctl::Choice(&[("button_areas", "Corners"), ("clickfinger", "Fingers")]),
        Pointer,
        "Touchpad",
        "touchpad click method right click"
    ),
    s!(
        "tp_scroll_method",
        Limen,
        "input.touchpad.scroll_method",
        "Scroll with",
        "",
        Ctl::Choice(&[("two_finger", "Two fingers"), ("edge", "Edge")]),
        Pointer,
        "Touchpad",
        "touchpad scroll method"
    ),
    // ── Windows (metator.toml) ───────────────────────────────────────
    s!(
        "wm_mode",
        Metator,
        "mode",
        "Window arrangement",
        "At login and for every workspace; a change applies now",
        Ctl::Choice(&[
            ("scrolling", "Scrolling"),
            ("tiling", "Tiling"),
            ("stacking", "Stacking")
        ]),
        Windows,
        "Arrangement",
        "scrolling tiling stacking floating mode arrangement columns"
    ),
    s!(
        "col_width",
        Metator,
        "columns.default_width",
        "New column width, exactly",
        "As a share of the screen, for a width of your own",
        float(0.1, 1.0, 0.05, 2, "", true),
        Windows,
        "Columns",
        "column width default"
    ),
    s!(
        "gap",
        Metator,
        "columns.gap",
        "Gap between windows",
        "",
        float(0.0, 512.0, 1.0, 0, " px", false),
        Windows,
        "Columns",
        "gaps spacing"
    ),
    s!(
        "outer_gap",
        Metator,
        "columns.outer_gap",
        "Gap at the screen edge",
        "",
        float(0.0, 512.0, 1.0, 0, " px", false),
        Windows,
        "Columns",
        "gaps margin outer"
    ),
    s!(
        "layout_default",
        Metator,
        "layout.default",
        "Layout for new workspaces",
        "In tiling mode; each workspace keeps the layout it is given",
        Ctl::Choice(TILING_LAYOUTS),
        Windows,
        "Layouts",
        "tiling layout master stack monocle grid spiral dwindle"
    ),
    s!(
        "ms_ratio",
        Metator,
        "layout.master_stack.ratio",
        "Master area",
        "Master and stack: the share of the master area",
        float(0.1, 0.9, 0.05, 2, "", true),
        Windows,
        "Layouts",
        "master stack ratio split"
    ),
    s!(
        "ms_masters",
        Metator,
        "layout.master_stack.masters",
        "Windows in the master area",
        "",
        int(0, 64, 1, ""),
        Windows,
        "Layouts",
        "master count"
    ),
    s!(
        "ms_orientation",
        Metator,
        "layout.master_stack.orientation",
        "Master area on the",
        "",
        Ctl::Choice(&[
            ("left", "Left"),
            ("top", "Top"),
            ("right", "Right"),
            ("bottom", "Bottom")
        ]),
        Windows,
        "Layouts",
        "master orientation side"
    ),
    s!(
        "spiral_ratio",
        Metator,
        "layout.spiral.ratio",
        "Spiral split",
        "Spiral and dwindle: the first split",
        float(0.1, 0.9, 0.05, 2, "", true),
        Windows,
        "Layouts",
        "spiral dwindle ratio"
    ),
    s!(
        "centre",
        Metator,
        "columns.centre",
        "Centre the focused column",
        "Never: scroll as little as possible. Always: keep it in the middle. When needed: centre it when it does not fit on screen beside the one before",
        Ctl::Choice(&[("never", "Never"), ("always", "Always"), ("on-overflow", "When needed")]),
        Windows,
        "Columns",
        "center centre scroll"
    ),
    s!(
        "centre_single",
        Metator,
        "columns.centre_single",
        "Centre a lone column",
        "A workspace with one column shows it in the middle, whatever the setting above says",
        Ctl::Toggle,
        Windows,
        "Columns",
        "center centre single one alone middle"
    ),
    s!(
        "snap",
        Metator,
        "stacking.snap",
        "Snap to screen edges",
        "Drag a window against an edge to fill half or a quarter",
        Ctl::Toggle,
        Windows,
        "Floating windows",
        "snapping tile half quarter"
    ),
    s!(
        "snap_edge",
        Metator,
        "stacking.snap_edge",
        "Snap distance",
        "How near the edge the pointer must be",
        int(0, 256, 1, " px"),
        Windows,
        "Floating windows",
        "snapping edge distance"
    ),
    s!(
        "snap_corner",
        Metator,
        "stacking.snap_corner",
        "Quarter zone",
        "The share of a side edge that snaps to a quarter",
        float(0.0, 0.5, 0.05, 2, "", true),
        Windows,
        "Floating windows",
        "snapping corner quarter"
    ),
    s!(
        "magnet",
        Metator,
        "stacking.magnet",
        "Magnetic edges",
        "Windows stick to each other within this distance; 0 is off",
        int(0, 256, 1, " px"),
        Windows,
        "Floating windows",
        "magnet sticky edges"
    ),
    s!(
        "remember",
        Metator,
        "stacking.remember",
        "Remember sizes and places",
        "Per application",
        Ctl::Toggle,
        Windows,
        "Floating windows",
        "remember geometry restore"
    ),
    s!(
        "state_file",
        Metator,
        "stacking.state_file",
        "Keep them across restarts in",
        "A file; empty keeps them for the session only",
        Ctl::Text {
            placeholder: "~/.local/state/victi/metator-windows.json"
        },
        Windows,
        "Floating windows",
        "state file persist"
    ),
    s!(
        "frames",
        Metator,
        "frames.enabled",
        "Window frames",
        "A border and a title bar drawn by the window manager",
        Ctl::Toggle,
        Windows,
        "Frames",
        "decorations titlebar border"
    ),
    s!(
        "frames_tiled",
        Metator,
        "frames.tiled",
        "Tiled windows show",
        "Floating windows always get the whole frame",
        Ctl::Choice(&[("border", "Border"), ("title", "Title bar"), ("none", "Nothing")]),
        Windows,
        "Frames",
        "decorations tiled"
    ),
    s!(
        "title_height",
        Metator,
        "frames.title_height",
        "Title bar height",
        "",
        int(16, 96, 2, " px"),
        Windows,
        "Frames",
        "titlebar height"
    ),
    s!(
        "buttons",
        Metator,
        "frames.buttons",
        "Buttons",
        "",
        Ctl::Choice(&[
            (":minimize,maximize,close", "Right"),
            ("close,maximize,minimize:", "Left"),
            (":close", "Close only"),
            (":", "None")
        ]),
        Windows,
        "Frames",
        "close maximize minimize buttons layout"
    ),
    s!(
        "follows_mouse",
        Metator,
        "focus.follows_mouse",
        "Focus follows the mouse",
        "The window under the pointer gets the keys",
        Ctl::Toggle,
        Windows,
        "Focus",
        "focus hover sloppy"
    ),
    s!(
        "activation",
        Metator,
        "focus.on_activation",
        "A window asking for attention",
        "",
        Ctl::Choice(&[("focus", "Focus it"), ("smart", "Smart"), ("urgent", "Mark it")]),
        Windows,
        "Focus",
        "urgent activation attention steal"
    ),
    s!(
        "hot_corners",
        Metator,
        "hot_corners.enabled",
        "Hot corners",
        "Each corner below runs its action when the pointer rests there",
        Ctl::Toggle,
        Windows,
        "Hot corners",
        "hot corner corners pointer rest edge"
    ),
    s!(
        "hot_corners_delay",
        Metator,
        "hot_corners.delay",
        "Wait",
        "How long the pointer rests in a corner first, for every corner",
        Ctl::Int {
            min: 0,
            max: 5000,
            step: 50,
            unit: " ms",
            presets: &[],
            slider: false
        },
        Windows,
        "Hot corners",
        "hot corner delay wait dwell"
    ),
    s!(
        "hot_corners_size",
        Metator,
        "hot_corners.size",
        "Corner size",
        "The square at each corner the pointer has to reach",
        Ctl::Int {
            min: 1,
            max: 64,
            step: 1,
            unit: " px",
            presets: &[],
            slider: false
        },
        Windows,
        "Hot corners",
        "hot corner size pixels"
    ),
    s!(
        "overview_zoom",
        Metator,
        "overview.zoom",
        "Zoom",
        "How large each workspace is drawn in the overview, a part of the screen",
        float(0.2, 0.8, 0.05, 2, "", true),
        Windows,
        "Overview",
        "overview zoom size scale workspaces expose"
    ),
    s!(
        "overview_wallpaper",
        Metator,
        "overview.wallpaper",
        "Wallpaper behind",
        "The workspaces float over the screen's wallpaper; off, over a plain colour",
        Ctl::Toggle,
        Windows,
        "Overview",
        "overview wallpaper background backdrop behind"
    ),
    s!(
        "overview_backdrop",
        Metator,
        "overview.backdrop",
        "Dim and blur",
        "Of the wallpaper behind: as the look draws it, or your own below",
        Ctl::Choice(&[("look", "The look's"), ("own", "My own")]),
        Windows,
        "Overview",
        "overview backdrop dim blur look"
    ),
    s!(
        "overview_dim",
        Metator,
        "overview.backdrop_dim",
        "Backdrop dim",
        "How much darker the wallpaper behind is, with your own dim and blur; 0 leaves it",
        Ctl::Int {
            min: 0,
            max: 90,
            step: 5,
            unit: " %",
            presets: &[],
            slider: true
        },
        Windows,
        "Overview",
        "overview backdrop dim darker"
    ),
    s!(
        "overview_blur",
        Metator,
        "overview.backdrop_blur",
        "Backdrop blur",
        "How soft the wallpaper behind is, with your own dim and blur; 0 leaves it sharp",
        Ctl::Int {
            min: 0,
            max: 64,
            step: 2,
            unit: " px",
            presets: &[],
            slider: true
        },
        Windows,
        "Overview",
        "overview backdrop blur soft frosted"
    ),
    s!(
        "overview_corner",
        Metator,
        "overview.hot_corner",
        "Hot corner",
        "The corner of every screen that opens the overview when the pointer rests there",
        Ctl::Choice(&[
            ("none", "None"),
            ("top-left", "Top left"),
            ("top-right", "Top right"),
            ("bottom-left", "Bottom left"),
            ("bottom-right", "Bottom right")
        ]),
        Windows,
        "Overview",
        "overview hot corner activities"
    ),
    s!(
        "overview_fingers",
        Metator,
        "overview.gesture_fingers",
        "Touchpad swipe",
        "Fingers swiped up to open the overview, down to close it; three takes the place of switching workspaces",
        Ctl::Choice(&[("four", "Four fingers"), ("three", "Three fingers"), ("off", "Off")]),
        Windows,
        "Overview",
        "overview gesture swipe fingers touchpad"
    ),
    s!(
        "effects_inactive_opacity",
        Metator,
        "effects.inactive_opacity",
        "Opacity without the focus",
        "Windows other than the focused one are this opaque; 1 leaves them",
        float(0.1, 1.0, 0.05, 2, "", true),
        Windows,
        "Effects",
        "effects opacity transparent translucent inactive unfocused"
    ),
    s!(
        "effects_inactive_dim",
        Metator,
        "effects.inactive_dim",
        "Dim without the focus",
        "Windows other than the focused one are dimmed this much; 0 leaves them",
        float(0.0, 1.0, 0.05, 2, "", true),
        Windows,
        "Effects",
        "effects dim darken inactive unfocused"
    ),
    s!(
        "effects_blur",
        Metator,
        "effects.blur",
        "Blur behind windows",
        "What is behind a translucent window is blurred this much; 0 is off",
        float(0.0, 64.0, 1.0, 0, " px", true),
        Windows,
        "Effects",
        "effects blur glass frosted translucent behind"
    ),
    s!(
        "effects_corner_radius",
        Metator,
        "effects.corner_radius",
        "Rounded corners",
        "Every window's corners, cut round; 0 is square",
        float(0.0, 64.0, 1.0, 0, " px", true),
        Windows,
        "Effects",
        "effects rounded corners radius round"
    ),
    s!(
        "effects_shadow",
        Metator,
        "effects.shadow",
        "Shadows",
        "A shadow under every window, larger under the focused one",
        Ctl::Toggle,
        Windows,
        "Effects",
        "effects shadow drop shadow depth"
    ),
    s!(
        "effects_shadow_radius",
        Metator,
        "effects.shadow_radius",
        "Shadow size",
        "How far the shadow reaches",
        float(0.0, 128.0, 2.0, 0, " px", true),
        Windows,
        "Effects",
        "effects shadow size radius blur"
    ),
    s!(
        "effects_fullscreen",
        Metator,
        "effects.fullscreen",
        "Effects on full-screen windows",
        "Off, a full-screen window (a game, a film) is shown as it is",
        Ctl::Toggle,
        Windows,
        "Effects",
        "effects fullscreen full screen games"
    ),
    s!(
        "effects_shader",
        Metator,
        "effects.shader",
        "Window shader",
        "A WGSL file every window is drawn through; one that is refused or too slow is switched off with a notice",
        Ctl::Text { placeholder: "None" },
        Windows,
        "Effects",
        "effects shader wgsl custom look file"
    ),
    s!(
        "fixed_workspaces",
        Metator,
        "fixed_workspaces.count",
        "Fixed workspaces",
        "0 keeps them dynamic: an empty one at the end, empty ones go. A number gives exactly that many, numbered 1 up across all displays, and keeps empty ones",
        int(0, 99, 1, ""),
        Windows,
        "Workspaces",
        "fixed workspaces number count static ten hyprland dynamic"
    ),
    s!(
        "xwayland",
        Limen,
        "xwayland.enabled",
        "X11 applications",
        "Programs that only speak X11; from the next session",
        Ctl::Toggle,
        Windows,
        "X11",
        "xwayland x11 legacy"
    ),
    s!(
        "xwayland_cmd",
        Limen,
        "xwayland.command",
        "X11 server",
        "Serves X11 programs; from the next session",
        Ctl::Text {
            placeholder: "xwayland-satellite"
        },
        Windows,
        "X11",
        "xwayland satellite"
    ),
    // ── Bar & notifications (shell.toml) ─────────────────────────────
    s!(
        "bar",
        Shell,
        "bar.enabled",
        "Show the bar",
        "",
        Ctl::Toggle,
        Bar,
        "Bar",
        "panel taskbar"
    ),
    s!(
        "bar_position",
        Shell,
        "bar.position",
        "Position",
        "",
        Ctl::Choice(&[("top", "Top"), ("bottom", "Bottom")]),
        Bar,
        "Bar",
        "panel top bottom edge"
    ),
    s!(
        "bar_height",
        Shell,
        "bar.height",
        "Island height",
        "The bar keeps 8 px more on either side; it grows when the text needs more",
        int(16, 256, 2, " px"),
        Bar,
        "Bar",
        "panel size height islands"
    ),
    s!(
        "show_date",
        Shell,
        "bar.clock.show_date",
        "Show the date",
        "Next to the time",
        Ctl::Toggle,
        Bar,
        "Clock",
        "date calendar"
    ),
    // ── the dock ──
    s!(
        "dock",
        Shell,
        "dock.enabled",
        "Show the dock",
        "At the bottom of every display; it takes no room from the windows",
        Ctl::Toggle,
        Bar,
        "Dock",
        "dock taskbar launcher favourites favorites pinned"
    ),
    s!(
        "dock_hide",
        Shell,
        "dock.hide",
        "Hide",
        "Under windows: away while a window covers it",
        Ctl::Choice(&[
            ("under-windows", "Under windows"),
            ("always", "Always"),
            ("never", "Never")
        ]),
        Bar,
        "Dock",
        "dock autohide hide show reserve"
    ),
    s!(
        "dock_icon",
        Shell,
        "dock.icon_size",
        "Icon size",
        "Smaller on a display too narrow for them all",
        int(24, 128, 4, " px"),
        Bar,
        "Dock",
        "dock icons size"
    ),
    s!(
        "dock_mag",
        Shell,
        "dock.magnification",
        "Magnification",
        "The icon under the pointer grows; 1 is off",
        float(1.0, 2.5, 0.1, 1, "×", true),
        Bar,
        "Dock",
        "dock zoom magnify grow hover"
    ),
    s!(
        "dock_launcher",
        Shell,
        "dock.launcher_button",
        "Applications button",
        "Opens the launcher, first in the dock",
        Ctl::Toggle,
        Bar,
        "Dock",
        "dock launcher applications grid"
    ),
    s!(
        "notif",
        Shell,
        "notifications.enabled",
        "Show notifications",
        "",
        Ctl::Toggle,
        Bar,
        "Notifications",
        "popups alerts"
    ),
    s!(
        "notif_pos",
        Shell,
        "notifications.position",
        "Corner",
        "",
        Ctl::Choice(&[
            ("top-left", "Top left"),
            ("top-right", "Top right"),
            ("bottom-left", "Bottom left"),
            ("bottom-right", "Bottom right")
        ]),
        Bar,
        "Notifications",
        "position corner"
    ),
    s!(
        "notif_timeout",
        Shell,
        "notifications.timeout_ms",
        "Time on screen",
        "0 keeps a popup until it is dismissed",
        Ctl::Int {
            min: 0,
            max: 600_000,
            step: 500,
            unit: " ms",
            presets: &[
                (0, "Until dismissed"),
                (3000, "3 seconds"),
                (5000, "5 seconds"),
                (10_000, "10 seconds"),
                (30_000, "30 seconds")
            ],
            slider: false
        },
        Bar,
        "Notifications",
        "timeout duration"
    ),
    s!(
        "notif_max",
        Shell,
        "notifications.max_visible",
        "At most on screen",
        "The rest wait their turn",
        int(1, 20, 1, ""),
        Bar,
        "Notifications",
        "visible count stack"
    ),
    s!(
        "dnd",
        Shell,
        "notifications.do_not_disturb",
        "Do not disturb at start",
        "Hold every popup but critical ones",
        Ctl::Toggle,
        Bar,
        "Notifications",
        "dnd quiet silence"
    ),
    s!(
        "launcher",
        Shell,
        "launcher.enabled",
        "Application launcher",
        "",
        Ctl::Toggle,
        Bar,
        "Launcher",
        "apps menu run"
    ),
    s!(
        "terminal",
        Shell,
        "launcher.terminal",
        "Terminal",
        "For entries that run in one; empty: the one Default apps chooses",
        Ctl::Words {
            placeholder: "The default terminal"
        },
        Bar,
        "Launcher",
        "console shell command"
    ),
    // ── finding files from the launcher ──
    s!(
        "files",
        Shell,
        "launcher.files.enabled",
        "Find files by name",
        "Typing in the launcher finds files too, below the applications",
        Ctl::Toggle,
        Bar,
        "Files in the launcher",
        "search find files documents index locate"
    ),
    s!(
        "files_user",
        Shell,
        "launcher.files.user_folders",
        "Your folders",
        "Desktop, Documents, Downloads, Music, Pictures, Videos, and your home folder",
        Ctl::Toggle,
        Bar,
        "Files in the launcher",
        "search folders home documents downloads pictures music videos desktop xdg"
    ),
    s!(
        "files_depth",
        Shell,
        "launcher.files.home_depth",
        "Home folder depth",
        "How many levels of the home folder itself; 0 leaves it out",
        int(0, 8, 1, " levels"),
        Bar,
        "Files in the launcher",
        "search home depth levels"
    ),
    s!(
        "files_hidden",
        Shell,
        "launcher.files.hidden",
        "Hidden files",
        "Names that start with a dot too",
        Ctl::Toggle,
        Bar,
        "File index",
        "search hidden dot files dotfiles"
    ),
    s!(
        "files_exclude",
        Shell,
        "launcher.files.exclude",
        "Left out",
        "Names, with what a folder of that name holds: * any letters, ? one; with a / a whole path",
        Ctl::Words {
            placeholder: "node_modules *.tmp"
        },
        Bar,
        "File index",
        "search exclude ignore skip patterns globs"
    ),
    s!(
        "files_max",
        Shell,
        "launcher.files.max_files",
        "At most",
        "Files and folders kept in the index; about 45 bytes of memory each",
        Ctl::Int {
            min: 1000,
            max: 10_000_000,
            step: 50_000,
            unit: " files",
            presets: &[
                (100_000, "100 000"),
                (500_000, "500 000"),
                (1_000_000, "1 000 000"),
                (5_000_000, "5 000 000")
            ],
            slider: false
        },
        Bar,
        "File index",
        "search limit maximum files"
    ),
    s!(
        "files_locate",
        Shell,
        "launcher.files.locate",
        "Also ask plocate",
        "For the rest of your home folder, from the system's daily list, where plocate is installed",
        Ctl::Toggle,
        Bar,
        "File index",
        "search locate plocate mlocate updatedb"
    ),
    s!(
        "session_menu",
        Shell,
        "session.enabled",
        "Session menu",
        "Lock, log out, suspend, restart, power off",
        Ctl::Toggle,
        Lock,
        "Session menu",
        "logout shutdown reboot power menu"
    ),
    s!(
        "countdown",
        Shell,
        "session.countdown",
        "Time to change your mind",
        "Before log out, restart and power off go ahead",
        int(1, 300, 1, " s"),
        Lock,
        "Session menu",
        "countdown confirm delay"
    ),
    s!(
        "lock_command",
        Shell,
        "session.lock_command",
        "Lock with",
        "The program that locks the screen",
        Ctl::Words {
            placeholder: "victi-lock"
        },
        Lock,
        "Session menu",
        "lock command program"
    ),
    s!(
        "osd",
        Shell,
        "osd.enabled",
        "On-screen display",
        "The card for volume, brightness and the keyboard's layout",
        Ctl::Toggle,
        Bar,
        "On-screen display",
        "osd volume brightness popup"
    ),
    s!(
        "osd_timeout",
        Shell,
        "osd.timeout_ms",
        "Time on screen",
        "After the last change",
        Ctl::Int {
            min: 100,
            max: 60_000,
            step: 100,
            unit: " ms",
            presets: &[],
            slider: false
        },
        Bar,
        "On-screen display",
        "osd timeout"
    ),
    s!(
        "osd_step",
        Shell,
        "osd.step",
        "Volume and brightness step",
        "Per key press",
        int(1, 25, 1, " %"),
        Bar,
        "On-screen display",
        "osd step volume brightness"
    ),
    // ── the player (shell.toml) ──────────────────────────────────────
    s!(
        "player",
        Shell,
        "player.enabled",
        "Full-screen player",
        "Super+Alt+M: what plays, over its own cover",
        Ctl::Toggle,
        Bar,
        "Player",
        "player media music now playing cover full screen"
    ),
    s!(
        "player_lyrics",
        Shell,
        "player.lyrics",
        "Lyrics from the internet",
        "Asks lrclib.net, sending the artist, title, album and length of what plays",
        Ctl::Toggle,
        Bar,
        "Player",
        "player lyrics lrclib internet network privacy"
    ),
    s!(
        "player_spectrum",
        Shell,
        "player.spectrum",
        "Spectrum",
        "What plays, along the bottom edge",
        Ctl::Toggle,
        Bar,
        "Player",
        "player spectrum visualizer audio bars"
    ),
    s!(
        "player_bands",
        Shell,
        "player.bands",
        "Spectrum bands",
        "More is finer",
        Ctl::Int {
            min: 8,
            max: 48,
            step: 4,
            unit: "",
            presets: &[(16, "16"), (24, "24"), (32, "32"), (48, "48")],
            slider: false
        },
        Bar,
        "Player",
        "player spectrum bands"
    ),
    // ── Screenshots & clipboard (shell.toml) ─────────────────────────
    s!(
        "shot",
        Shell,
        "screenshot.enabled",
        "Screenshots",
        "Print and Super+Shift+S",
        Ctl::Toggle,
        Capture,
        "Screenshots",
        "screenshot print screen capture"
    ),
    s!(
        "shot_folder",
        Shell,
        "screenshot.folder",
        "Folder",
        "Empty is Pictures/Screenshots",
        Ctl::Text {
            placeholder: "~/Pictures/Screenshots"
        },
        Capture,
        "Screenshots",
        "screenshot folder directory save"
    ),
    s!(
        "shot_name",
        Shell,
        "screenshot.file_name",
        "File name",
        "A strftime pattern ending in .png",
        Ctl::Text {
            placeholder: "Screenshot_%Y-%m-%d_%H-%M-%S.png"
        },
        Capture,
        "Screenshots",
        "screenshot file name pattern"
    ),
    s!(
        "shot_copy",
        Shell,
        "screenshot.copy",
        "Copy to the clipboard",
        "",
        Ctl::Toggle,
        Capture,
        "Screenshots",
        "screenshot clipboard copy"
    ),
    s!(
        "shot_notify",
        Shell,
        "screenshot.notify",
        "Say where it was saved",
        "A notification (a failure is always said)",
        Ctl::Toggle,
        Capture,
        "Screenshots",
        "screenshot notification"
    ),
    s!(
        "clip",
        Shell,
        "clipboard.enabled",
        "Clipboard history",
        "Super+V; kept in memory only",
        Ctl::Toggle,
        Capture,
        "Clipboard",
        "clipboard history paste"
    ),
    s!(
        "clip_entries",
        Shell,
        "clipboard.max_entries",
        "Entries kept",
        "The oldest go first",
        Ctl::Int {
            min: 1,
            max: 1000,
            step: 10,
            unit: "",
            presets: &[(10, "10"), (50, "50"), (100, "100"), (500, "500")],
            slider: false
        },
        Capture,
        "Clipboard",
        "clipboard history size entries"
    ),
    s!(
        "clip_bytes",
        Shell,
        "clipboard.max_bytes",
        "Memory for the history",
        "All entries together",
        Ctl::Int {
            min: 1 << 20,
            max: 1 << 30,
            step: 1 << 20,
            unit: " bytes",
            presets: &[
                (1 << 24, "16 MiB"),
                (1 << 26, "64 MiB"),
                (1 << 28, "256 MiB"),
                (1 << 30, "1 GiB")
            ],
            slider: false
        },
        Capture,
        "Clipboard",
        "clipboard history memory bytes"
    ),
    s!(
        "clip_lock",
        Shell,
        "clipboard.clear_on_lock",
        "Forget it when the screen locks",
        "",
        Ctl::Toggle,
        Capture,
        "Clipboard",
        "clipboard clear lock privacy"
    ),
    s!(
        "clip_pics",
        Shell,
        "clipboard.keep_pictures",
        "Keep pictures too",
        "Off keeps text only",
        Ctl::Toggle,
        Capture,
        "Clipboard",
        "clipboard images pictures"
    ),
    // ── Advanced ─────────────────────────────────────────────────────
    s!(
        "host",
        Shell,
        "shell.host",
        "Shared scene processes",
        "Off: a process per scene, slower to start, a crash takes down one scene only",
        Ctl::Toggle,
        Advanced,
        "Shell",
        "shell host process scaena"
    ),
    // ── Passwords (shell.toml) ───────────────────────────────────────
    s!(
        "polkit_agent",
        Shell,
        "polkit.agent",
        "Ask for passwords",
        "The shell's dialog when a program needs an administrator's password; off: none, for another agent of your own",
        Ctl::Toggle,
        Lock,
        "Passwords",
        "polkit agent password administrator authentication pkexec sudo root"
    ),
    // ── The welcome tour (shell.toml) ────────────────────────────────
    s!(
        "welcome_show",
        Shell,
        "welcome.show",
        "Show the welcome tour on the first login",
        "Shown once, until it is finished or skipped; off: never by itself (it can still be opened here)",
        Ctl::Toggle,
        About,
        "Welcome tour",
        "welcome tour introduction first login onboarding getting started help"
    ),
    // ── The network and Bluetooth dialog (shell.toml) ────────────────
    s!(
        "network_agent",
        Shell,
        "network.agent",
        "Ask for network passwords",
        "The shell's dialog when a network or a VPN needs a password; it leaves them to nm-applet while that runs. Off: none (joining a new secured network then needs another agent)",
        Ctl::Toggle,
        Network,
        "Network dialog",
        "agent password wifi secret nm-applet dialog netagent"
    ),
    s!(
        "bluetooth_agent",
        Shell,
        "bluetooth.agent",
        "Answer pairing requests",
        "The shell's dialog when a device pairs by itself or wants a service; it leaves them to blueman-applet while that runs",
        Ctl::Toggle,
        Bluetooth,
        "Pairing dialog",
        "agent pairing pin passkey code blueman dialog"
    ),
    // ── Updates (shell.toml) ─────────────────────────────────────────
    s!(
        "updates_check",
        Shell,
        "updates.check",
        "Count pending updates",
        "A count in the bar's status island, and a terminal that installs them. Counting asks the package mirrors (checkupdates downloads the package lists), so it is off until you turn it on; never on a metered connection or a battery below 20 %",
        Ctl::Toggle,
        Bar,
        "Updates",
        "updates upgrade pacman checkupdates arch packages aur"
    ),
    s!(
        "updates_interval",
        Shell,
        "updates.interval",
        "Look every",
        "Hours between two counts",
        Ctl::Int {
            min: 1,
            max: 168,
            step: 1,
            unit: " h",
            presets: &[
                (1, "Every hour"),
                (6, "Every 6 hours"),
                (24, "Once a day"),
                (168, "Once a week")
            ],
            slider: false
        },
        Bar,
        "Updates",
        "updates interval hours"
    ),
    s!(
        "updates_command",
        Shell,
        "updates.command",
        "Count with",
        "A command printing a line per update (\"name old -> new\"), as the user, never as root",
        Ctl::Words {
            placeholder: "checkupdates"
        },
        Bar,
        "Updates",
        "updates checkupdates command"
    ),
    s!(
        "updates_aur",
        Shell,
        "updates.aur_command",
        "Count the AUR with",
        "An AUR helper's count, such as paru -Qua; empty for none",
        Ctl::Words {
            placeholder: "paru -Qua"
        },
        Bar,
        "Updates",
        "updates aur paru yay helper"
    ),
    s!(
        "updates_action",
        Shell,
        "updates.action",
        "Update… runs",
        "What the bar's Update… starts: a terminal, where pacman asks for your password",
        Ctl::Words {
            placeholder: "victi-shell terminal -- sudo pacman -Syu"
        },
        Bar,
        "Updates",
        "updates upgrade terminal pacman sudo"
    ),
    // ── Lock & power (shell.toml) ────────────────────────────────────
    s!(
        "idle_after",
        Shell,
        "lock.idle_after",
        "Lock after",
        "Without input; a change counts from the next lock",
        Ctl::Int {
            min: 0,
            max: 86_400,
            step: 30,
            unit: " s",
            presets: &[
                (0, "Never"),
                (60, "1 minute"),
                (120, "2 minutes"),
                (300, "5 minutes"),
                (600, "10 minutes"),
                (900, "15 minutes"),
                (1800, "30 minutes"),
                (3600, "1 hour")
            ],
            slider: false
        },
        Lock,
        "Lock",
        "idle timeout screensaver"
    ),
    s!(
        "monitors_off",
        Shell,
        "lock.monitors_off_after",
        "Turn the monitors off after",
        "Without input, counted like the lock; any input turns them on, and a playing video keeps them on. A change counts from the next lock",
        Ctl::Int {
            min: 0,
            max: 86_400,
            step: 60,
            unit: " s",
            presets: &[
                (0, "Never"),
                (120, "2 minutes"),
                (300, "5 minutes"),
                (600, "10 minutes"),
                (900, "15 minutes"),
                (1800, "30 minutes"),
                (3600, "1 hour")
            ],
            slider: false
        },
        Lock,
        "Lock",
        "monitors screen display power off dpms blank energy"
    ),
    s!(
        "lock_sleep",
        Shell,
        "lock.lock_before_sleep",
        "Lock before sleep",
        "On suspend or hibernate; from the next session",
        Ctl::Toggle,
        Lock,
        "Lock",
        "suspend hibernate sleep"
    ),
    s!(
        "lock_warm",
        Shell,
        "lock.keep_warm",
        "Keep the lock screen ready",
        "After an unlock, how long the lock screen stays ready on the graphics card, so the next lock shows sooner",
        Ctl::Int {
            min: 0,
            max: 3600,
            step: 30,
            unit: " s",
            presets: &[
                (0, "Let go at once"),
                (60, "1 minute"),
                (300, "5 minutes"),
                (900, "15 minutes")
            ],
            slider: false
        },
        Lock,
        "Lock",
        "memory graphics fast warm"
    ),
    s!(
        "lock_follow_look",
        Shell,
        "lock.follow_look",
        "Lock screen follows the look",
        "A look may give the lock screen a face: the clock, the picture, the layout around the password field. The field, the password and the keyboard stay the lock's own; a face never sees what you type, reaches no network and runs no program",
        Ctl::Toggle,
        Lock,
        "Lock",
        "look face theme lock screen appearance"
    ),
    s!(
        "lock_media_title",
        Shell,
        "lock.media_title",
        "Show what plays on the lock screen",
        "A look's face may show the title of the music or video playing; off, it only knows whether something plays",
        Ctl::Toggle,
        Lock,
        "Lock",
        "media music title player privacy"
    ),
];

/// Keys the pages handle with controls of their own (not plain settings).
pub static STRUCTURED: &[(Kind, &str, Page)] = &[
    (Kind::Limen, "input.keyboard.layout", Page::Keyboard),
    (Kind::Limen, "input.keyboard.variant", Page::Keyboard),
    (Kind::Limen, "input.keyboard.options", Page::Keyboard),
    (Kind::Limen, "output[]", Page::Displays),
    (Kind::Metator, "bindings[]", Page::Shortcuts),
    (Kind::Metator, "layout.cycle", Page::Windows),
    (Kind::Metator, "columns.presets", Page::Windows),
    (Kind::Metator, "workspaces[]", Page::Windows),
    (Kind::Metator, "hot_corners.corner[]", Page::Windows),
    (Kind::Metator, "pointer_bindings[]", Page::Shortcuts),
    (Kind::Metator, "rules[]", Page::Rules),
    (Kind::Metator, "frames.rules[]", Page::Rules),
    (Kind::Shell, "bar.modules_left", Page::Bar),
    (Kind::Shell, "bar.modules_center", Page::Bar),
    (Kind::Shell, "bar.modules_right", Page::Bar),
    (Kind::Shell, "bar.clock.format", Page::Bar),
    (Kind::Shell, "session.actions", Page::Lock),
    (Kind::Shell, "wallpaper.outputs", Page::Displays),
    (Kind::Shell, "bar.outputs", Page::Displays),
    (Kind::Shell, "dock.pinned", Page::Bar),
    (Kind::Shell, "launcher.files.folders", Page::Bar),
    (Kind::Shell, "dock.outputs", Page::Displays),
    (Kind::Shell, "lock.pam_service", Page::Lock),
    (Kind::Shell, "widgets.item[]", Page::Widgets),
    // Appearance → Look applies it through the shell (msg look apply).
    (Kind::Victi, "look.id", Page::Appearance),
    // Plugins: turned on with their approval, and their options (rows of
    // their own manifests' schemas).
    (Kind::Victi, "plugins.enabled", Page::Plugins),
    (Kind::Victi, "plugins.options", Page::Plugins),
    // Plugins' shortcuts: rows of Keyboard shortcuts, Plugins (pkey:ID:ACTION).
    (Kind::Victi, "plugins.keys", Page::Shortcuts),
    // Plugins' key remaps and keyboard modes, on or off: rows of Keyboard,
    // Plugins' keys (pkeys:ID).
    (Kind::Victi, "plugins.keys_off", Page::Keyboard),
    // The applied look's own options (its `[options]`): rows `look:ID:KEY`.
    (Kind::Victi, "look.options", Page::Appearance),
    // The person's arrangement of a look's places (Appearance, Arrange):
    // rows `arrange:PLACE`, while the shell says the look's places.
    (Kind::Victi, "look.arrangement", Page::Appearance),
];

/// Settings a page shows that no part of the desktop reads (yet), by id,
/// and what to say instead of their explanation: they are shown switched
/// off, so nobody changes something that does nothing. Found by reading
/// the parts (docs/architecture.md, "What reads each key").
pub static UNREAD: &[(&str, &str)] = &[("gpu", "Only \"software\" is read, by nested or headless limen")];

pub fn setting(id: &str) -> Option<&'static Setting> {
    SETTINGS.iter().find(|s| s.id == id)
}

/// The plain settings of a page, in the catalogue's order.
pub fn of_page(page: Page) -> impl Iterator<Item = &'static Setting> {
    SETTINGS.iter().filter(move |s| s.page == page)
}

/// Settings the desktop has but victi-config does not yet: shown switched
/// off, with what is missing.
pub struct Missing {
    pub page: Page,
    pub section: &'static str,
    pub label: &'static str,
    pub desc: &'static str,
}

pub static MISSING: &[Missing] = &[];
