//! Plugins: small additions that work under any look (victi-session's
//! docs/plugins.md).
//!
//! * [`manifest`]: `plugin.toml`, its kinds, its permissions;
//! * [`scan`]: what a plugin's folder holds, its content hash, the Luau
//!   checks (no colour, font or size; the kit's icons);
//! * [`icons`]: the kit's icon names;
//! * here: where plugins are, finding one, which may run and why not, and
//!   the scripts metator loads for the enabled ones.
//!
//! The folder walk, the content hash and the approvals are looks' code,
//! shared ([`crate::package`], [`crate::approvals`]).

pub mod icons;
pub mod keys;
pub mod manifest;
pub mod remap;
pub mod scan;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub use manifest::{Kind, Manifest, Permissions, Provide};

use crate::PluginsConfig;
use crate::approvals::{Approvals, Standing};
use crate::look::Origin;
use crate::look::version::Version;

/// The plugin API level this VictiDE has (`victi.api`, `requires.api`).
pub const API: u32 = 1;

/// A plugin found on disk.
#[derive(Debug, Clone)]
pub struct Plugin {
    pub manifest: Manifest,
    pub dir: PathBuf,
    pub origin: Origin,
}

impl Plugin {
    pub fn id(&self) -> &str {
        &self.manifest.plugin.id
    }

    /// Reads `dir/plugin.toml`. The folder's name must be the plugin's id.
    pub fn load(dir: &Path, origin: Origin) -> Result<Plugin, String> {
        let path = dir.join("plugin.toml");
        let meta = std::fs::metadata(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        if meta.len() > 64 * 1024 {
            return Err(format!("{}: larger than 64 KiB", path.display()));
        }
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let manifest = Manifest::parse(&text)?;
        let name = dir.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name != manifest.plugin.id {
            return Err(format!(
                "{}: its folder is not named after its id \"{}\"",
                dir.display(),
                manifest.plugin.id
            ));
        }
        if origin == Origin::User && crate::look::manifest::reserved_id(&manifest.plugin.id) {
            return Err(format!(
                "{}: \"{}\" is VictiDE's own id; only the system's folder holds it",
                dir.display(),
                manifest.plugin.id
            ));
        }
        Ok(Plugin {
            manifest,
            dir: dir.to_owned(),
            origin,
        })
    }

    /// Checks its folder: what it holds, its hash, what it asks.
    pub fn check(&self) -> Result<scan::Findings, String> {
        scan::check_dir(&self.dir, &self.manifest)
    }
}

fn data_home() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|h| !h.is_empty())
                .map(|h| PathBuf::from(h).join(".local/share"))
        })
}

/// The user's plugins folder: `$XDG_DATA_HOME/victi/plugins`.
pub fn user_dir() -> Option<PathBuf> {
    data_home().map(|d| d.join("victi/plugins"))
}

/// A plugin's own data folder: `$XDG_DATA_HOME/victi/plugin-data/ID`.
pub fn data_dir(id: &str) -> Option<PathBuf> {
    data_home().map(|d| d.join("victi/plugin-data").join(id))
}

/// The system's plugins folders: `victi/plugins` in each of
/// `$XDG_DATA_DIRS`; `VICTI_PLUGINS_SYSTEM` names them outright.
pub fn system_dirs() -> Vec<PathBuf> {
    if let Some(v) = std::env::var_os("VICTI_PLUGINS_SYSTEM").filter(|v| !v.is_empty()) {
        return std::env::split_paths(&v).filter(|p| p.is_absolute()).collect();
    }
    let dirs = std::env::var("XDG_DATA_DIRS").ok().filter(|v| !v.is_empty());
    let dirs = dirs.as_deref().unwrap_or("/usr/local/share:/usr/share");
    let mut out: Vec<PathBuf> = Vec::new();
    for d in dirs.split(':').filter(|d| d.starts_with('/')) {
        let p = PathBuf::from(d).join("victi/plugins");
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

/// Where plugins' approvals are kept: `$XDG_STATE_HOME/victi/plugin-approvals.toml`.
pub fn approvals_path() -> Option<PathBuf> {
    crate::approvals::state_dir().map(|d| d.join("plugin-approvals.toml"))
}

/// The approvals as they are now (none when there is no file).
pub fn approvals() -> Approvals {
    approvals_path().map(|p| Approvals::load(&p)).unwrap_or_default()
}

/// Finds a plugin by id: the user's folder first (except for VictiDE's
/// reserved ids), then the system's.
pub fn find(id: &str) -> Result<Plugin, String> {
    if !crate::look::manifest::valid_id(id) {
        return Err(format!("\"{id}\" is not a plugin id"));
    }
    let mut tried: Vec<(PathBuf, Origin)> = Vec::new();
    if !crate::look::manifest::reserved_id(id)
        && let Some(u) = user_dir()
    {
        tried.push((u.join(id), Origin::User));
    }
    for s in system_dirs() {
        tried.push((s.join(id), Origin::System));
    }
    for (dir, origin) in tried {
        if dir.join("plugin.toml").is_file() {
            return Plugin::load(&dir, origin);
        }
    }
    Err(format!("no plugin \"{id}\" is installed"))
}

/// Every installed plugin (the user's shadowing the system's of the same
/// id), by name, and those that could not be read, with why.
pub fn list() -> (Vec<Plugin>, Vec<(PathBuf, String)>) {
    let mut out: Vec<Plugin> = Vec::new();
    let mut bad = Vec::new();
    let mut seen = BTreeSet::new();
    let mut folders: Vec<(PathBuf, Origin)> = Vec::new();
    if let Some(u) = user_dir() {
        folders.push((u, Origin::User));
    }
    for s in system_dirs() {
        folders.push((s, Origin::System));
    }
    for (folder, origin) in folders {
        let Ok(rd) = std::fs::read_dir(&folder) else { continue };
        let mut dirs: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.join("plugin.toml").is_file())
            .collect();
        dirs.sort();
        for d in dirs {
            let name = d.file_name().and_then(|n| n.to_str()).unwrap_or("").to_owned();
            if name.contains(".new") || name.ends_with(".old") || seen.contains(&name) {
                continue;
            }
            if origin == Origin::User && crate::look::manifest::reserved_id(&name) {
                bad.push((
                    d,
                    format!("\"{name}\" is VictiDE's own id; only the system's folder holds it"),
                ));
                continue;
            }
            match Plugin::load(&d, origin) {
                Ok(p) => {
                    seen.insert(name);
                    out.push(p);
                }
                Err(e) => bad.push((d, e)),
            }
        }
    }
    out.sort_by(|a, b| {
        a.manifest
            .plugin
            .name
            .to_lowercase()
            .cmp(&b.manifest.plugin.name.to_lowercase())
    });
    (out, bad)
}

/// Whether a plugin may run, and if not, why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Readiness {
    /// Its files are approved; their hash.
    Runs { hash: String },
    /// Its files are not the approved ones: what is new (empty: the same
    /// asks, other files).
    NeedsApproval { new: BTreeSet<String>, hash: String },
    /// This VictiDE cannot run it.
    Unsupported(String),
    /// Its folder breaks a rule.
    Broken(String),
}

impl Readiness {
    pub fn state(&self) -> &'static str {
        match self {
            Readiness::Runs { .. } => "ready",
            Readiness::NeedsApproval { .. } => "needs-approval",
            Readiness::Unsupported(_) => "unsupported",
            Readiness::Broken(_) => "failed",
        }
    }

    pub fn why(&self) -> String {
        match self {
            Readiness::Runs { .. } => String::new(),
            Readiness::NeedsApproval { new, .. } if new.is_empty() => {
                "its files changed since you approved it: approve it again".into()
            }
            Readiness::NeedsApproval { new, .. } => format!(
                "asks for what you have not approved: {}",
                new.iter().cloned().collect::<Vec<_>>().join(", ")
            ),
            Readiness::Unsupported(w) | Readiness::Broken(w) => w.clone(),
        }
    }
}

/// Whether `p` may run here with `approvals`: what this VictiDE can run,
/// its folder's rules, and an approval of exactly these files. A carried
/// over approval (an update that asks no more) counts as approved here only
/// once recorded ([`approve`] records it; `victi-plugin install` does).
pub fn readiness(p: &Plugin, approvals: &Approvals) -> Readiness {
    if let Some(why) = p.manifest.unmet(Version::victide()) {
        return Readiness::Unsupported(why);
    }
    let f = match p.check() {
        Ok(f) => f,
        Err(e) => return Readiness::Broken(e),
    };
    match approvals.standing(p.id(), &p.manifest.plugin.version, &f.hash, &f.asks) {
        Standing::Approved => Readiness::Runs { hash: f.hash },
        Standing::CarriedOver { .. } => Readiness::NeedsApproval {
            new: BTreeSet::new(),
            hash: f.hash,
        },
        Standing::Ask { new } | Standing::More { added: new, .. } => Readiness::NeedsApproval { new, hash: f.hash },
        Standing::Unknown { .. } => Readiness::NeedsApproval {
            new: f.asks.clone(),
            hash: f.hash,
        },
    }
}

/// Records the person's approval of a plugin's files as they are now.
pub fn approve(p: &Plugin) -> Result<(), String> {
    let path = approvals_path().ok_or("no state folder ($XDG_STATE_HOME or $HOME)")?;
    let f = p.check()?;
    let mut a = Approvals::load(&path);
    match a.standing(p.id(), &p.manifest.plugin.version, &f.hash, &f.asks) {
        Standing::CarriedOver { from, from_hash } => {
            a.carry(p.id(), &p.manifest.plugin.version, &f.hash, f.asks, &from, &from_hash)
        }
        _ => a.record(p.id(), &p.manifest.plugin.version, &f.hash, f.asks, None),
    }
    a.save(&path)
}

/// Turns a plugin on or off in `dir/victi.toml` (`[plugins] enabled`),
/// as the settings interface writes it: comments kept. Whether it changed.
/// Enabling does not check the plugin: the caller asks for approval first.
pub fn set_enabled(dir: &Path, id: &str, on: bool) -> Result<bool, String> {
    use crate::settings::edit::{KeyPath, Op};
    use crate::settings::store::{Kind as File, Store};
    if !crate::look::manifest::valid_id(id) {
        return Err(format!("\"{id}\" is not a plugin id"));
    }
    let mut store = Store::open(dir);
    store.doc_mut(File::Victi).reload();
    let path = KeyPath::parse("plugins.enabled");
    let now: Vec<String> = store
        .doc(File::Victi)
        .value_at(&path)
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect();
    let at = now.iter().position(|x| x == id);
    let op = match (on, at) {
        (true, None) => Op::Append(path, toml::Value::String(id.to_owned())),
        (false, Some(i)) => Op::RemoveItem(path, i),
        _ => return Ok(false),
    };
    let what = format!("Plugin {id}: {}", if on { "on" } else { "off" });
    store
        .apply(File::Victi, &op, &what)
        .map_err(|r| crate::settings::iface::refused(File::Victi, r))?;
    Ok(true)
}

/// One script of an enabled plugin, as metator loads it.
#[derive(Debug, Clone, PartialEq)]
pub struct MetatorScript {
    /// `plugin:ID`, or `plugin:ID/NAME` when it has several.
    pub name: String,
    pub id: String,
    pub path: PathBuf,
    pub source: String,
    /// Its options, as they are in effect.
    pub options: std::collections::BTreeMap<String, toml::Value>,
    /// `[permissions] wm`.
    pub wm: Vec<String>,
    /// `[permissions] run` (what `spawn` may start).
    pub run: Vec<String>,
}

/// The scripts metator loads for the enabled plugins that may run, in the
/// order they were enabled; and why each other enabled one does not load.
pub fn metator_scripts(cfg: &PluginsConfig) -> (Vec<MetatorScript>, Vec<(String, String)>) {
    // Nothing enabled: nothing read, not even the approvals.
    if cfg.enabled.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let approvals = approvals();
    let mut out = Vec::new();
    let mut skipped = Vec::new();
    for id in &cfg.enabled {
        let p = match find(id) {
            Ok(p) => p,
            Err(e) => {
                skipped.push((id.clone(), e));
                continue;
            }
        };
        let Some(mt) = &p.manifest.metator else { continue };
        match readiness(&p, &approvals) {
            Readiness::Runs { .. } => {}
            other => {
                skipped.push((id.clone(), other.why()));
                continue;
            }
        }
        let (options, _) = crate::options::values(&p.manifest.options, cfg.options.get(id));
        let several = mt.scripts.len() > 1;
        for s in &mt.scripts {
            let path = p.dir.join(s);
            match std::fs::read_to_string(&path) {
                Ok(source) => {
                    let stem = s.rsplit('/').next().unwrap_or(s).trim_end_matches(".luau");
                    out.push(MetatorScript {
                        name: if several {
                            format!("plugin:{id}/{stem}")
                        } else {
                            format!("plugin:{id}")
                        },
                        id: id.clone(),
                        path,
                        source,
                        options: options.clone(),
                        wm: p.manifest.permissions.wm.clone(),
                        run: p.manifest.permissions.run.clone(),
                    })
                }
                Err(e) => skipped.push((id.clone(), format!("{}: {e}", path.display()))),
            }
        }
    }
    (out, skipped)
}

#[cfg(test)]
mod tests;
