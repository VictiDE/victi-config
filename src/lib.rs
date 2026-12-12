//! Settings schema, loader and watcher shared by all parts of VictiDE.
//!
//! * [`SharedConfig`] is `victi.toml`, read by everything.
//! * [`MetatorConfig`] is `metator.toml`.
//! * [`LimenConfig`] is `limen.toml` (the compositor).
//! * [`ShellConfig`] is `shell.toml` (the shell).
//! * [`load_dir`] / [`load_file`] / [`load_str`] read and validate a file.
//! * [`watch`] delivers a whole new validated value whenever the file changes.
//! * [`xdg`] reads the freedesktop.org files every program picks another
//!   by: the installed applications, the default application of a type
//!   (`mimeapps.list`) and the default terminal (`xdg-terminals.list`).
//! * [`settings`] is the settings as a person changes them: the catalogue,
//!   edits that keep the file's comments, and the interface any program
//!   shows and changes them through.
//! * [`look`] reads looks: their manifests, what they hold and ask for,
//!   and a style's values written into the shell's scenes.
//! * [`plugin`] reads plugins: their manifests, what they hold and ask for,
//!   whether one may run; [`package`] and [`approvals`] are what looks and
//!   plugins share (folders, the content hash, the person's approvals).
//! * [`options`]: the options a plugin (or a look) declares, as rows of
//!   the settings interface.
//! * [`fx`]: effect shaders a look or a plugin gives the compositor, and
//!   the plan the shell resolves them into.

pub mod approvals;
pub mod arrange;
pub mod error;
pub mod fx;
pub mod load;
pub mod look;
pub mod migrate;
pub mod options;
pub mod package;
pub mod plugin;
pub mod schema;
pub mod settings;
pub mod watch;
pub mod xdg;

pub use error::{ConfigError, ErrorKind};
pub use load::{ConfigFile, config_dir, load_dir, load_file, load_str, new_file_text};
pub use schema::corners::{HotCorner, HotCornersConfig, corner_name};
pub use schema::effects::{EffectsConfig, RuleTint};
pub use schema::features::{
    BluetoothConfig, ClipboardConfig, HostConfig, NIGHT_LIGHT_KELVIN, NetworkConfig, NightLightConfig,
    NightLightSchedule, OsdConfig, PlayerConfig, PolkitConfig, ScreenshotConfig, SessionAction, SessionConfig,
    TimeOfDay, UpdatesConfig, WallpaperConfig, WallpaperFit, WallpaperMode, WallpaperOutput, WelcomeConfig,
};
pub use schema::frames::{FrameButton, FrameButtons, FrameRule, FramesConfig, TiledFrame};
pub use schema::layout::{
    Centre, LayoutConfig, LayoutKind, MAX_STRUT, MasterStackConfig, Orientation, SpiralConfig, StrutsConfig,
};
pub use schema::limen::{
    AccelProfile, ClickMethod, CursorConfig, Curve, InputConfig, KeyboardConfig, LimenConfig, MotionConfig,
    OutputConfig, OutputMode, PointerConfig, Position, RenderConfig, ScrollMethod, ShaderSource, ShadersConfig,
    TouchpadConfig, Transform, Vrr, WorkspaceMotion, XwaylandConfig,
};
pub use schema::metator::{
    Action, Activation, Binding, Chord, ColumnsConfig, FocusConfig, KeyboardLayout, MetatorConfig, Mode, Modifiers,
    PointerAction, PointerBinding, PointerButton, PointerChord, SizeChange,
};
pub use schema::overview::{BackdropSource, OverviewConfig, OverviewCorner, OverviewFingers};
pub use schema::rules::{Pattern, Rule, RulePosition, SECRET_APPS, WindowSize, default_rules};
pub use schema::shared::{Appearance, Color, LookConfig, Palette, PluginsConfig, Scheme, SharedConfig, Theme};
pub use schema::shell::{
    BAR_GAP, BUILTIN_COMPONENTS, BarConfig, BarModule, BarOutputs, BarPosition, ClockConfig, ComponentConfig,
    ComponentName, Corner, DockConfig, DockHide, FilesConfig, LauncherConfig, LockConfig, NotificationsConfig,
    ShellConfig,
};
pub use schema::widgets::{WeatherConfig, WeatherUnits, WidgetItem, WidgetOption, WidgetSize, WidgetsConfig};
pub use schema::workspaces::{FixedWorkspacesConfig, MAX_FIXED_WORKSPACES, SnapZone, StackingConfig, WorkspaceConfig};
pub use watch::{ConfigEvent, WatchHandle, watch, watch_channel, watch_with};

/// The schema version this crate reads and writes (victi.toml, metator.toml,
/// limen.toml; shell.toml has its own, [`SHELL_VERSION`]).
pub const CURRENT_VERSION: u32 = 1;

/// shell.toml's schema version. 2: `[bar] height` is the height of the
/// bar's islands (the bar keeps 8 px more on either side), where in 1 it
/// was the bar's whole height; a version-1 file is read as it was meant
/// (`ShellConfig::read_version_1`).
pub const SHELL_VERSION: u32 = 2;
