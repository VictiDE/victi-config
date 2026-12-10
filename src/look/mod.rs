//! Looks: whole setups of the desktop (victi-session's docs/looks.md).
//!
//! * [`manifest`]: `look.toml`, its kinds and their rules;
//! * [`style`]: a style's values written into the shell's design system;
//! * [`scan`]: what a look's folder holds and asks for, its content hash;
//! * [`approvals`]: the person's approvals of looks that run logic;
//! * [`face`]: a look's lock and login screen faces, layout and style only;
//! * [`suggest`]: settings a look offers;
//! * [`derived`]: looks made on another look, and the look in effect;
//! * here: where looks are, finding one by id, the frame palette a look
//!   gives under the person's own.

pub mod approvals;
pub mod derived;
pub mod face;
pub mod manifest;
pub mod scan;
pub mod style;
pub mod suggest;
pub mod version;

use std::path::{Path, PathBuf};

pub use manifest::{DEFAULT_ID, Kind, Manifest, NEVER, REPLACEABLE};
pub use version::{Level, Range, Version};

use crate::{Color, Palette, Scheme, SharedConfig};

/// Where a look was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    User,
    System,
    /// Not installed: the built-in empty `victi` look.
    BuiltIn,
}

impl Origin {
    pub fn name(self) -> &'static str {
        match self {
            Origin::User => "user",
            Origin::System => "system",
            Origin::BuiltIn => "built-in",
        }
    }
}

/// A look found on disk (or the built-in default).
#[derive(Debug, Clone)]
pub struct Look {
    pub manifest: Manifest,
    /// Its folder (`None` for the built-in default).
    pub dir: Option<PathBuf>,
    pub origin: Origin,
    /// A derived look in effect ([`derived::effective`]): what it is made
    /// of. `None` for any look as it is installed.
    pub derived: Option<Box<derived::Derived>>,
}

impl Look {
    pub fn id(&self) -> &str {
        &self.manifest.look.id
    }

    /// VictiDE's own look with nothing in it: "no look".
    pub fn builtin_default() -> Look {
        Look {
            manifest: Manifest::parse(
                "[look]\nid = \"victi\"\nname = \"VictiDE\"\nversion = \"1.0.0\"\nauthor = \"VictiDE\"\nkind = \"style\"\n",
            )
            .expect("the built-in look"),
            dir: None,
            origin: Origin::BuiltIn,
            derived: None,
        }
    }

    /// Reads `dir/look.toml`. The folder's name must be the look's id.
    pub fn load(dir: &Path, origin: Origin) -> Result<Look, String> {
        let text = std::fs::read_to_string(dir.join("look.toml")).map_err(|e| format!("{}: {e}", dir.display()))?;
        let manifest = Manifest::parse(&text)?;
        let name = dir.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name != manifest.look.id {
            return Err(format!(
                "{}: its folder is not named after its id \"{}\"",
                dir.display(),
                manifest.look.id
            ));
        }
        if origin == Origin::User && manifest::reserved_id(&manifest.look.id) {
            return Err(format!(
                "{}: \"{}\" is VictiDE's own id; only the system's folder holds it",
                dir.display(),
                manifest.look.id
            ));
        }
        Ok(Look {
            manifest,
            dir: Some(dir.to_owned()),
            origin,
            derived: None,
        })
    }

    /// Whether it is the default look with nothing to apply.
    pub fn is_plain(&self) -> bool {
        self.manifest.look.kind == Kind::Style && self.manifest.style.is_empty() && !self.manifest.has_face()
    }
}

/// The user's looks folder: `$XDG_DATA_HOME/victi/looks`.
pub fn user_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|h| !h.is_empty())
                .map(|h| PathBuf::from(h).join(".local/share"))
        })
        .map(|d| d.join("victi/looks"))
}

/// The system's looks folders: `victi/looks` in each of `$XDG_DATA_DIRS`
/// (`/usr/local/share:/usr/share` without it). `VICTI_LOOKS_SYSTEM`
/// names them outright (tests, a build tree), separated by `:`.
pub fn system_dirs() -> Vec<PathBuf> {
    if let Some(v) = std::env::var_os("VICTI_LOOKS_SYSTEM").filter(|v| !v.is_empty()) {
        return std::env::split_paths(&v).filter(|p| p.is_absolute()).collect();
    }
    let dirs = std::env::var("XDG_DATA_DIRS").ok().filter(|v| !v.is_empty());
    let dirs = dirs.as_deref().unwrap_or("/usr/local/share:/usr/share");
    let mut out: Vec<PathBuf> = Vec::new();
    for d in dirs.split(':').filter(|d| d.starts_with('/')) {
        let p = PathBuf::from(d).join("victi/looks");
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

/// Finds a look by id: the user's folder first (except for VictiDE's
/// reserved ids), then the system's. `victi` not installed is the
/// built-in default.
pub fn find(id: &str) -> Result<Look, String> {
    if !manifest::valid_id(id) {
        return Err(format!("\"{id}\" is not a look id"));
    }
    let mut tried: Vec<(PathBuf, Origin)> = Vec::new();
    if !manifest::reserved_id(id)
        && let Some(u) = user_dir()
    {
        tried.push((u.join(id), Origin::User));
    }
    for s in system_dirs() {
        tried.push((s.join(id), Origin::System));
    }
    for (dir, origin) in tried {
        if dir.join("look.toml").is_file() {
            return Look::load(&dir, origin);
        }
    }
    if id == DEFAULT_ID {
        return Ok(Look::builtin_default());
    }
    Err(format!("no look \"{id}\" is installed"))
}

/// The system's copy of a look the person also has in their own folder,
/// when its version is another: its version and folder. The person's copy
/// is the one used (docs/looks.md, §2), so an update that came with a
/// package stays unseen until they remove theirs: `victi-look list` and
/// Settings' look card say so.
pub fn system_copy(l: &Look) -> Option<(String, PathBuf)> {
    if l.origin != Origin::User {
        return None;
    }
    system_dirs().into_iter().find_map(|d| {
        let dir = d.join(l.id());
        let s = Look::load(&dir, Origin::System).ok()?;
        (s.manifest.look.version != l.manifest.look.version).then(|| (s.manifest.look.version.clone(), dir))
    })
}

/// Every installed look (the user's shadowing the system's of the same id),
/// and those that could not be read, with why. The default is always listed.
pub fn list() -> (Vec<Look>, Vec<(PathBuf, String)>) {
    let mut looks: Vec<Look> = Vec::new();
    let mut bad = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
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
            .filter(|p| p.join("look.toml").is_file())
            .collect();
        dirs.sort();
        for d in dirs {
            let name = d.file_name().and_then(|n| n.to_str()).unwrap_or("").to_owned();
            if name.contains(".new") || name.ends_with(".old") || seen.contains(&name) {
                continue;
            }
            match Look::load(&d, origin) {
                Ok(l) => {
                    seen.insert(name);
                    looks.push(l);
                }
                Err(e) => bad.push((d, e)),
            }
        }
    }
    if !seen.contains(DEFAULT_ID) {
        looks.push(Look::builtin_default());
    }
    looks.sort_by(|a, b| {
        (a.id() != DEFAULT_ID, a.manifest.look.name.to_lowercase())
            .cmp(&(b.id() != DEFAULT_ID, b.manifest.look.name.to_lowercase()))
    });
    (looks, bad)
}

/// The frame palette in effect: the look's (for the scheme), with every
/// colour victi.toml `[theme.palette]` sets over it.
pub fn effective_palette(look: &Manifest, shared: &SharedConfig) -> Palette {
    look_palette(look, shared.appearance.scheme).under(&shared.theme.palette)
}

/// The look's own frame palette for a scheme.
pub fn look_palette(look: &Manifest, scheme: Scheme) -> Palette {
    let mut p = Palette::default();
    for (name, c) in &look.style.palette {
        let v = if scheme == Scheme::Light { c.light() } else { c.dark() };
        if let Ok(color) = v.parse::<Color>() {
            p.set(name, Some(color));
        }
    }
    p
}

/// The colours of the look's palette victi.toml does not set: what a
/// shell pushes to metator with `set-palette`.
pub fn palette_to_push(look: &Manifest, shared: &SharedConfig) -> Vec<(&'static str, Color)> {
    let own = look_palette(look, shared.appearance.scheme);
    Palette::NAMES
        .iter()
        .filter(|n| shared.theme.palette.get(n).is_none())
        .filter_map(|n| own.get(n).map(|c| (*n, c)))
        .collect()
}

/// Whether `program` (a name, or a path) can be run: a path that is an
/// executable file, or a name found in one of `dirs`.
pub fn program_found(program: &str, dirs: &[PathBuf]) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let runnable = |p: &Path| {
        p.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    if program.contains('/') {
        return runnable(Path::new(program));
    }
    dirs.iter().any(|d| runnable(&d.join(program)))
}

/// The compat folder (`hyprctl`, `pleamar`) a shell look's programs find
/// first: `SCAENA_COMPAT_BIN`, else `PREFIX/lib/victi/compat/bin` beside
/// this program's `PREFIX/bin`, as scaena finds it.
pub fn compat_bin() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("SCAENA_COMPAT_BIN").filter(|d| !d.is_empty()) {
        return Some(d.into());
    }
    let exe = std::env::current_exe().ok()?;
    Some(exe.parent()?.parent()?.join("lib/victi/compat/bin"))
}

/// A shell look's programs that are not installed here: those of
/// `[shell.optional]` and those it starts with itself (`[shell] autostart`),
/// each with what stops working without it, looked for in the look's `bin/`
/// (`dir`), the compat folder and `PATH`. The look comes up without them.
pub fn missing_programs(m: &Manifest, dir: Option<&Path>, compat_bin: Option<&Path>) -> Vec<(String, String)> {
    let Some(sh) = &m.shell else { return Vec::new() };
    let mut dirs: Vec<PathBuf> = Vec::new();
    dirs.extend(dir.map(|d| d.join("bin")));
    dirs.extend(compat_bin.map(Path::to_path_buf));
    dirs.extend(
        std::env::var_os("PATH")
            .map(|p| std::env::split_paths(&p).collect::<Vec<_>>())
            .unwrap_or_default(),
    );
    let mut out: Vec<(String, String)> = Vec::new();
    for cmd in &sh.autostart {
        let Some(prog) = cmd.first() else { continue };
        if prog.starts_with("bin/") || program_found(prog, &dirs) || out.iter().any(|(p, _)| p == prog) {
            continue;
        }
        let what = sh
            .optional
            .get(prog)
            .cloned()
            .unwrap_or_else(|| format!("`{}`, which the look starts with itself, is not started", cmd.join(" ")));
        out.push((prog.clone(), what));
    }
    for (prog, what) in &sh.optional {
        if !program_found(prog, &dirs) && !out.iter().any(|(p, _)| p == prog) {
            out.push((prog.clone(), what.clone()));
        }
    }
    out
}

/// A hook of `[effects]` as the install dialog says it.
fn effect_words(hook: &str) -> &str {
    match hook {
        "open" => "windows opening",
        "close" => "windows closing",
        "resize" => "windows changing size",
        "minimize" => "windows minimising",
        "restore" => "windows restored",
        "to_workspace" => "windows sent to another workspace",
        "focus" => "the window taking the keyboard",
        "workspace" => "switching workspace",
        "lock" => "the lock coming",
        "unlock" => "the unlock",
        "move" => "windows dragged",
        "post" => "every window, always",
        other => other,
    }
}

/// What a look changes, each a clause with its verb ("changes the window
/// frames' colours", "replaces the whole shell"), as `victi-look info` lists
/// them and the install dialog says them ("It changes …; replaces …").
/// Its suggestions are said apart (each is offered); none for VictiDE's own.
pub fn changes(m: &Manifest) -> Vec<String> {
    let s = &m.style;
    let mut out = Vec::new();
    if let Some(b) = &m.base {
        out.push(format!("is made on the look {} ({})", b.id, b.version));
        if !b.options.is_empty() {
            out.push(format!(
                "sets its options {}",
                b.options.keys().cloned().collect::<Vec<_>>().join(", ")
            ));
        }
        if !m.arrangement.is_empty() {
            out.push("arranges its panel and menus".into());
        }
        for c in m.components.keys() {
            out.push(scan::describe_line(&format!("component {c}")));
        }
    }
    let n = s.tokens.len() + s.glass.len() + s.theme.len() + s.materials.len();
    if n > 0 {
        out.push(format!(
            "changes {n} sizes, radii, glass and motion values of the shell"
        ));
    }
    if !s.colors.is_empty() {
        out.push(format!(
            "changes the colours {}",
            s.colors.keys().cloned().collect::<Vec<_>>().join(", ")
        ));
    }
    if !s.palette.is_empty() {
        out.push("changes the window frames' colours".into());
    }
    if !s.motion.is_empty() || !m.effects.is_empty() {
        out.push("changes the window animations".into());
    }
    if !m.effects.is_empty() {
        out.push(format!(
            "draws {} with shaders of its own",
            m.effects.keys().map(|h| effect_words(h)).collect::<Vec<_>>().join(", ")
        ));
    }
    if s.fonts.icons.is_some() {
        out.push("changes the icon font".into());
    }
    if !m.parts.is_empty() {
        out.push(format!(
            "replaces {}",
            m.parts.keys().cloned().collect::<Vec<_>>().join(", ")
        ));
    }
    if m.shell.is_some() {
        out.push("replaces the whole shell".into());
    }
    if m.shell.as_ref().is_some_and(|s| s.settings) {
        out.push("shows VictiDE's settings in its own settings and can change every one of them".into());
    }
    // A face never sees what is typed: said so where it is said at all.
    match (&m.lock.face, &m.greeter.face) {
        (Some(_), Some(_)) => out.push(
            "gives the lock screen and the login screen a face (what is around the password field; it never sees what you type)".into(),
        ),
        (Some(_), None) => out.push(
            "gives the lock screen a face (what is around the password field; it never sees what you type)".into(),
        ),
        (None, Some(_)) => out.push(
            "gives the login screen a face, if an administrator chooses it (what is around the login card)".into(),
        ),
        (None, None) => {}
    }
    out
}

#[cfg(test)]
mod tests;
