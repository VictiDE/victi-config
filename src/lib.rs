//! Settings schema, loader and watcher shared by all parts of VictiDE.
//!
//! * [`SharedConfig`] is `victi.toml`, read by everything.
//! * [`MetatorConfig`] is `metator.toml`.
//! * [`load_dir`] / [`load_file`] / [`load_str`] read and validate a file.
//! * [`watch`] delivers a whole new validated value whenever the file changes.
//!
//! `limen.toml` and `shell.toml` are not defined yet.

pub mod error;
pub mod load;
pub mod migrate;
pub mod schema;
pub mod watch;

pub use error::{ConfigError, ErrorKind};
pub use load::{ConfigFile, config_dir, load_dir, load_file, load_str};
pub use schema::metator::{
    Action, Binding, Chord, ColumnsConfig, MetatorConfig, Modifiers, Mode,
};
pub use schema::shared::{Appearance, Color, Scheme, SharedConfig};
pub use watch::{ConfigEvent, WatchHandle, watch, watch_channel, watch_with};

/// The schema version this crate reads and writes.
pub const CURRENT_VERSION: u32 = 1;
