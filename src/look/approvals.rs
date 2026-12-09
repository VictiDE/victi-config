//! Approvals of looks that run logic (`$XDG_STATE_HOME/victi/look-approvals.toml`):
//! the code is [`crate::approvals`], shared with plugins.

use std::path::PathBuf;

pub use crate::approvals::{Approval, Approvals, Standing, state_dir};

pub fn default_path() -> Option<PathBuf> {
    state_dir().map(|d| d.join("look-approvals.toml"))
}

/// Why a look approved before does not run as it is now, said for the
/// person (`msg look status`, the notification, Settings): its version,
/// the one they allowed, and what it asks beyond that. None when it may
/// run, or was never approved (then it is simply asked).
pub fn refusal(name: &str, version: &str, standing: &Standing) -> Option<String> {
    match standing {
        Standing::More { from, added, .. } => Some(format!(
            "{name} {version} asks for more than {from}, which you allowed: it also {}. It does not run until you allow it in Settings, Appearance, Look",
            added
                .iter()
                .map(|l| super::scan::describe_line(l))
                .collect::<Vec<_>>()
                .join("; ")
        )),
        Standing::Unknown { from, why } => Some(format!(
            "{name} {version} changed since you allowed {from}, and {why}. It does not run until you allow it again in Settings, Appearance, Look"
        )),
        _ => None,
    }
}
