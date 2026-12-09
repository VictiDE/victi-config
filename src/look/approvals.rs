//! Approvals of looks that run logic (`$XDG_STATE_HOME/victi/look-approvals.toml`):
//! the code is [`crate::approvals`], shared with plugins.

use std::path::PathBuf;

pub use crate::approvals::{Approval, Approvals, Standing, state_dir};

pub fn default_path() -> Option<PathBuf> {
    state_dir().map(|d| d.join("look-approvals.toml"))
}
