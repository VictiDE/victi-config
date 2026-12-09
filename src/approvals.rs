//! Approvals of looks that run logic and of plugins: per id, version and
//! content hash (of their files: see [`Approvals::standing`]), with what
//! was approved. Looks' are kept in `$XDG_STATE_HOME/victi/look-approvals.toml`
//! ([`crate::look::approvals::default_path`]), plugins' in
//! `plugin-approvals.toml` ([`crate::plugin::approvals_path`]).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The form an approval's `asks` were recorded in. 0 (no `form` in the
/// file): what VictiDE recorded up to 0.3.0, the lines of
/// [`crate::look::scan::Asks::lines`] with services, programs run, the
/// shell's own programs and the network only. 2: those and settings access
/// (`settings`), the optional programs (`optional P`) and programs whose
/// name is worked out as they run (`run ?`), the lines of [`FORM2_KINDS`].
pub const FORM: u32 = 2;

/// The lines a form-0 approval could not have held: a look whose asks have
/// one of these cannot be compared with such an approval.
pub const FORM2_KINDS: [&str; 3] = ["settings", "optional ", "run ?"];

fn form2_line(l: &str) -> bool {
    FORM2_KINDS
        .iter()
        .any(|k| if k.ends_with(' ') { l.starts_with(k) } else { l == *k })
}

/// One approval.
///
/// Unknown fields are skipped (not refused): a file written by a newer
/// VictiDE is still read, and what it adds is dropped when this one saves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Approval {
    pub id: String,
    pub version: String,
    pub hash: String,
    /// [`crate::look::scan::Asks::lines`] as approved.
    pub asks: BTreeSet<String>,
    /// Seconds since 1970, when it was given.
    #[serde(default)]
    pub at: u64,
    /// The version it was carried over from, when an update asked no more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carried_from: Option<String>,
    /// The content hash of the files it was carried over from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carried_hash: Option<String>,
    /// The form `asks` is in ([`FORM`]; 0 when the file has none).
    #[serde(default)]
    pub form: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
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

/// What an approval is worth for a look or plugin as it is now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// Approved for this id and content hash: these very files.
    Approved,
    /// The approval of another version or other files of the same id asked
    /// for at least as much: carried over without a question (recorded
    /// with [`Approvals::carry`]).
    CarriedOver { from: String, from_hash: String },
    /// Never approved: asked; `new` is everything it asks.
    Ask { new: BTreeSet<String> },
    /// Approved before (version `from`), and this asks for more: `added`
    /// is what the approval did not cover, `had` what it did.
    More {
        from: String,
        added: BTreeSet<String>,
        had: BTreeSet<String>,
    },
    /// Approved before (version `from`), but that approval cannot be
    /// compared with what this asks: `why`.
    Unknown { from: String, why: String },
}

impl Standing {
    /// What may run without a question: these files, or files asking no more.
    pub fn may_run(&self) -> bool {
        matches!(self, Standing::Approved | Standing::CarriedOver { .. })
    }

    /// What the person is asked to allow: everything when it was never
    /// approved or cannot be compared, else what was added.
    pub fn to_ask<'a>(&'a self, asks: &'a BTreeSet<String>) -> &'a BTreeSet<String> {
        match self {
            Standing::Ask { new } => new,
            Standing::More { added, .. } => added,
            _ => asks,
        }
    }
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

    /// What an approval of `id` is worth for the look (or plugin) as it is
    /// now: the one rule the tool (`victi-look`), the supervisor and Settings
    /// all apply.
    ///
    /// An approval is of the files: the same id and content hash (which
    /// covers every file, the manifest and its version included) stay
    /// approved whatever `asks` says. `asks` is VictiDE's reading of those
    /// files, and a newer VictiDE may read the same files into other lines
    /// (it did: 0.3.0-rc.4 read a Luau command line as a shell does): an
    /// update of VictiDE must not take back an approval of a look whose
    /// files did not change. Only a change of the files does.
    ///
    /// Other files of the same id (an update, a downgrade, the system's copy
    /// replaced by its package, the person's own copy edited) are carried
    /// over when they ask for no more: every line of `asks` was in the
    /// approval's (a program, service, own program, optional program added
    /// or renamed, the network or settings access newly asked, is more;
    /// fewer is not). An approval recorded before settings access, optional
    /// programs and programs named as they run were lines ([`FORM`]) cannot
    /// say whether those were approved: a look asking any of them is
    /// [`Standing::Unknown`] against it, never carried.
    /// (`_version` is the manifest's, which the hash covers already.)
    pub fn standing(&self, id: &str, _version: &str, hash: &str, asks: &BTreeSet<String>) -> Standing {
        if self.approval.iter().any(|a| a.id == id && a.hash == hash) {
            return Standing::Approved;
        }
        // (`record` keeps one approval per id; a file edited by hand may
        // hold more: the first that covers it carries.)
        let mut last: Option<&Approval> = None;
        for a in self.approval.iter().filter(|a| a.id == id) {
            last = Some(a);
            if a.form < FORM && asks.iter().any(|l| form2_line(l)) {
                continue;
            }
            if asks.is_subset(&a.asks) {
                return Standing::CarriedOver {
                    from: a.version.clone(),
                    from_hash: a.hash.clone(),
                };
            }
        }
        let Some(a) = last else {
            return Standing::Ask { new: asks.clone() };
        };
        if a.form < FORM && asks.iter().any(|l| form2_line(l)) {
            let not_said: Vec<&str> = asks.iter().filter(|l| form2_line(l)).map(String::as_str).collect();
            return Standing::Unknown {
                from: a.version.clone(),
                why: format!(
                    "the approval of {} was recorded by an older VictiDE, which did not keep whether it allowed {}",
                    a.version,
                    not_said.join(", ")
                ),
            };
        }
        Standing::More {
            from: a.version.clone(),
            added: asks.difference(&a.asks).cloned().collect(),
            had: a.asks.clone(),
        }
    }

    pub fn is_approved(&self, id: &str, version: &str, hash: &str, asks: &BTreeSet<String>) -> bool {
        self.standing(id, version, hash, asks) == Standing::Approved
    }

    /// Records files that asked no more as approved, carried over from the
    /// approval of `from` (`from_hash`): only ever by the person's own
    /// session, in their own approvals file.
    pub fn carry(&mut self, id: &str, version: &str, hash: &str, asks: BTreeSet<String>, from: &str, from_hash: &str) {
        self.record(id, version, hash, asks, Some(from.to_owned()));
        if let Some(a) = self.approval.iter_mut().find(|a| a.id == id) {
            a.carried_hash = Some(from_hash.to_owned());
        }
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
            carried_hash: None,
            form: FORM,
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
                from: "2026.12.5".into(),
                from_hash: "h1".into()
            }
        );
        assert!(matches!(
            a.standing("vitreus", "2026.12.5", "h2", &now),
            Standing::More { .. }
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
            Standing::CarriedOver {
                from: "1.0.0".into(),
                from_hash: "h1".into()
            }
        );
        assert_eq!(
            a.standing("aurora", "1.2.0", "h3", &set(&["service bar clock", "run wget"])),
            Standing::More {
                from: "1.0.0".into(),
                added: set(&["run wget"]),
                had: set(&["service bar clock", "run curl", "network"]),
            }
        );
        // Never approved: everything is asked.
        assert_eq!(
            a.standing("other", "1.0.0", "h1", &set(&["network"])),
            Standing::Ask { new: set(&["network"]) }
        );
    }

    /// "No more", line by line: each kind of permission added is more,
    /// fewer of any is not, and a renamed program is one added.
    #[test]
    fn no_more_is_every_line_already_approved() {
        let base = set(&[
            "service shell clock",
            "service shell workspaces",
            "run awww",
            "run hyprctl",
            "bin bin/iris",
            "optional grim",
            "settings",
        ]);
        let mut a = Approvals::default();
        a.record("v", "1", "h1", base.clone(), None);
        let with = |extra: &str| {
            let mut s = base.clone();
            s.insert(extra.to_owned());
            s
        };
        for extra in [
            "network",
            "run curl",
            "service shell media",
            "service bar clock",
            "bin bin/other",
            "optional slurp",
            "run ?",
        ] {
            assert_eq!(
                a.standing("v", "2", "h2", &with(extra)),
                Standing::More {
                    from: "1".into(),
                    added: set(&[extra]),
                    had: base.clone()
                },
                "{extra}"
            );
        }
        // A program renamed: the new name is more.
        let mut renamed = base.clone();
        renamed.remove("run awww");
        renamed.insert("run swww".into());
        assert!(
            matches!(a.standing("v", "2", "h2", &renamed), Standing::More { added, .. } if added == set(&["run swww"]))
        );
        // Fewer of every kind, or the same: carried over.
        let fewer = set(&["service shell clock", "run hyprctl"]);
        assert!(a.standing("v", "2", "h2", &fewer).may_run());
        assert!(a.standing("v", "2", "h2", &base).may_run());
        assert!(a.standing("v", "2", "h2", &BTreeSet::new()).may_run());
    }

    /// A downgrade is held to the same rule.
    #[test]
    fn a_downgrade_is_carried_or_refused_by_the_same_rule() {
        let mut a = Approvals::default();
        a.record("v", "2.0", "h2", set(&["run a", "run b"]), None);
        assert_eq!(
            a.standing("v", "1.0", "h1", &set(&["run a"])),
            Standing::CarriedOver {
                from: "2.0".into(),
                from_hash: "h2".into()
            }
        );
        assert!(matches!(
            a.standing("v", "1.0", "h1", &set(&["run a", "run c"])),
            Standing::More { .. }
        ));
    }

    /// An approval recorded before settings access and optional programs
    /// were lines says nothing about them: never carried to files that ask
    /// for them, carried to files that do not.
    #[test]
    fn an_approval_of_the_older_form_cannot_be_compared_with_the_new_kinds() {
        let old = r#"
[[approval]]
id = "vitreus"
version = "2026.12.5-7"
hash = "h7"
asks = ["network", "run hyprctl", "service shell clock"]
at = 1765000000
"#;
        let a: Approvals = toml::from_str(old).unwrap();
        assert_eq!(a.approval[0].form, 0);
        for new in ["settings", "optional grim", "run ?"] {
            let asks = set(&["run hyprctl", new]);
            match a.standing("vitreus", "2026.12.5-8", "h8", &asks) {
                Standing::Unknown { from, why } => {
                    assert_eq!(from, "2026.12.5-7");
                    assert!(why.contains(new), "{why}");
                }
                other => panic!("{new}: {other:?}"),
            }
        }
        assert!(
            a.standing("vitreus", "2026.12.5-8", "h8", &set(&["run hyprctl", "network"]))
                .may_run()
        );
        // The same files stay approved, whatever the form.
        assert_eq!(
            a.standing("vitreus", "2026.12.5-7", "h7", &set(&["settings"])),
            Standing::Approved
        );
        // Recorded again now, the new kinds compare.
        let mut b = a.clone();
        b.record("vitreus", "2026.12.5-8", "h8", set(&["run hyprctl", "settings"]), None);
        assert!(
            b.standing("vitreus", "2026.12.5-9", "h9", &set(&["settings"]))
                .may_run()
        );
    }

    #[test]
    fn a_carry_is_recorded_with_where_it_came_from() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("look-approvals.toml");
        let mut a = Approvals::default();
        a.record("v", "1", "h1", set(&["run a"]), None);
        let Standing::CarriedOver { from, from_hash } = a.standing("v", "2", "h2", &set(&["run a"])) else {
            panic!()
        };
        a.carry("v", "2", "h2", set(&["run a"]), &from, &from_hash);
        a.save(&path).unwrap();
        let back = Approvals::load(&path);
        assert_eq!(back.approval.len(), 1);
        let r = &back.approval[0];
        assert_eq!((r.version.as_str(), r.hash.as_str()), ("2", "h2"));
        assert_eq!(r.carried_from.as_deref(), Some("1"));
        assert_eq!(r.carried_hash.as_deref(), Some("h1"));
        assert_eq!(r.form, FORM);
        assert_eq!(back.standing("v", "2", "h2", &set(&["run a"])), Standing::Approved);
    }

    /// A file written by a newer VictiDE (a field this one does not know)
    /// is still read: its approvals are not lost.
    #[test]
    fn a_newer_file_is_still_read() {
        let newer = r#"
[[approval]]
id = "v"
version = "1"
hash = "h1"
asks = ["run a"]
form = 3
signed_by = "someone"
"#;
        let a: Approvals = toml::from_str(newer).unwrap();
        assert_eq!(a.standing("v", "1", "h1", &set(&["run a"])), Standing::Approved);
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
