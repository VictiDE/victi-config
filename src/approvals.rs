//! Approvals of looks that run logic and of plugins: per id, version and
//! content hash (of their files: see [`Approvals::standing`]), with what
//! was approved. Looks' are kept in `$XDG_STATE_HOME/victi/look-approvals.toml`
//! ([`crate::look::approvals::default_path`]), plugins' in
//! `plugin-approvals.toml` ([`crate::plugin::approvals_path`]).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// One approval.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Approval {
    pub id: String,
    pub version: String,
    pub hash: String,
    /// [`super::scan::Asks::lines`] as approved.
    pub asks: BTreeSet<String>,
    /// Seconds since 1970, when it was given.
    #[serde(default)]
    pub at: u64,
    /// The version it was carried over from, when an update asked no more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carried_from: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Approvals {
    #[serde(default)]
    pub approval: Vec<Approval>,
}

/// `$XDG_STATE_HOME/victi` (`~/.local/state/victi`).
pub fn state_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_STATE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|h| !h.is_empty())
                .map(|h| PathBuf::from(h).join(".local/state"))
        })
        .map(|d| d.join("victi"))
}

/// What an approval is worth against an earlier one of the same look or plugin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// Approved for this id and content hash: these very files.
    Approved,
    /// An approval of another version or hash of the same look asked for
    /// at least as much: carried over without a question.
    CarriedOver { from: String },
    /// Must be asked; `new` is what no earlier approval covered.
    Ask { new: BTreeSet<String> },
}

impl Approvals {
    pub fn load(path: &Path) -> Approvals {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| toml::from_str(&t).ok())
            .unwrap_or_default()
    }

    /// Written beside and renamed, 0600 in a 0700 folder.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
        let dir = path.parent().ok_or("no folder")?;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
            .map_err(|e| e.to_string())?;
        let text = toml::to_string(self).map_err(|e| e.to_string())?;
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("approvals");
        let tmp = dir.join(format!(".{name}.{}", std::process::id()));
        {
            use std::io::Write;
            let mut f = std::fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(&tmp)
                .map_err(|e| e.to_string())?;
            f.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
            f.sync_all().map_err(|e| e.to_string())?;
        }
        std::fs::rename(&tmp, path).map_err(|e| e.to_string())
    }

    /// What an approval of `id` is worth for the look as it is now.
    ///
    /// An approval is of the look's files: the same id and content hash
    /// (which covers every file, the manifest and its version included)
    /// stay approved whatever `asks` says. `asks` is VictiDE's reading of
    /// those files, and a newer VictiDE may read the same files into other
    /// lines (it did: 0.3.0-rc.4 read a Luau command line as a shell
    /// does): an update of VictiDE must not take back an approval of a look
    /// whose files did not change. Only a change of the files does.
    /// (`_version` is the manifest's, which the hash covers already.)
    pub fn standing(&self, id: &str, _version: &str, hash: &str, asks: &BTreeSet<String>) -> Standing {
        if self.approval.iter().any(|a| a.id == id && a.hash == hash) {
            return Standing::Approved;
        }
        let mut covered: BTreeSet<String> = BTreeSet::new();
        for a in self.approval.iter().filter(|a| a.id == id) {
            if asks.is_subset(&a.asks) {
                return Standing::CarriedOver {
                    from: a.version.clone(),
                };
            }
            covered.extend(a.asks.iter().cloned());
        }
        Standing::Ask {
            new: asks.difference(&covered).cloned().collect(),
        }
    }

    pub fn is_approved(&self, id: &str, version: &str, hash: &str, asks: &BTreeSet<String>) -> bool {
        self.standing(id, version, hash, asks) == Standing::Approved
    }

    /// Records an approval (replacing the look's earlier ones).
    pub fn record(
        &mut self,
        id: &str,
        version: &str,
        hash: &str,
        asks: BTreeSet<String>,
        carried_from: Option<String>,
    ) {
        self.approval.retain(|a| a.id != id);
        let at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        self.approval.push(Approval {
            id: id.to_owned(),
            version: version.to_owned(),
            hash: hash.to_owned(),
            asks,
            at,
            carried_from,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(items: &[&str]) -> BTreeSet<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn an_approval_is_for_id_version_and_hash() {
        let mut a = Approvals::default();
        a.record("aurora", "1.0.0", "h1", set(&["service bar clock"]), None);
        assert!(a.is_approved("aurora", "1.0.0", "h1", &set(&["service bar clock"])));
        assert!(!a.is_approved("aurora", "1.0.0", "h2", &set(&["service bar clock"])));
        assert!(!a.is_approved("other", "1.0.0", "h1", &set(&["service bar clock"])));
    }

    #[test]
    fn the_same_files_stay_approved_when_victide_reads_them_otherwise() {
        // As 0.3.0-rc.3 recorded it: its reading of a Luau command line.
        let rc3 = r#"
[[approval]]
id = "vitreus"
version = "2026.12.5"
hash = "h1"
asks = ["bin bin/iris", "network", "run bin:$PATH\"", "run t=$(command", "service shell clock"]
at = 1765000000
"#;
        let a: Approvals = toml::from_str(rc3).unwrap();
        // A newer VictiDE reads the same files (same hash) into other lines.
        let now = set(&["bin bin/iris", "network", "run sh", "run foot", "service shell clock"]);
        assert_eq!(a.standing("vitreus", "2026.12.5", "h1", &now), Standing::Approved);
        // A change of the files is asked again (here: no more than before,
        // so carried over without a question, and recorded anew).
        let less = set(&["bin bin/iris", "network", "service shell clock"]);
        assert_eq!(
            a.standing("vitreus", "2026.12.5", "h2", &less),
            Standing::CarriedOver {
                from: "2026.12.5".into()
            }
        );
        assert!(matches!(
            a.standing("vitreus", "2026.12.5", "h2", &now),
            Standing::Ask { .. }
        ));
        // Another look's approval is not this one's.
        assert!(matches!(
            a.standing("other", "2026.12.5", "h1", &now),
            Standing::Ask { .. }
        ));
    }

    #[test]
    fn an_update_asking_no_more_is_carried_over_and_one_asking_more_is_asked() {
        let mut a = Approvals::default();
        a.record(
            "aurora",
            "1.0.0",
            "h1",
            set(&["service bar clock", "run curl", "network"]),
            None,
        );
        assert_eq!(
            a.standing("aurora", "1.1.0", "h2", &set(&["service bar clock"])),
            Standing::CarriedOver { from: "1.0.0".into() }
        );
        assert_eq!(
            a.standing("aurora", "1.2.0", "h3", &set(&["service bar clock", "run wget"])),
            Standing::Ask {
                new: set(&["run wget"])
            }
        );
    }

    #[test]
    fn approvals_are_saved_and_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state/look-approvals.toml");
        let mut a = Approvals::default();
        a.record("aurora", "1.0.0", "h1", set(&["network"]), None);
        a.save(&path).unwrap();
        assert_eq!(Approvals::load(&path), a);
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
    }
}
