//! Derived looks: a look made on another one, its **base**, that carries only
//! what it changes (victi-session's docs/looks.md, §11).
//!
//! A derived look (`kind = "derived"`, `[base] id`, `version`) ships values
//! of `[style]` (tokens, glass, colours, the frames' palette, materials, a
//! wallpaper), a default arrangement of its base's places (`[arrangement]`),
//! defaults for its base's options (`[base.options]`), a lock and login
//! screen face, `[effects]`, and its own scenes for **extension points** its
//! base declares (`[components.NAME]`, each written for one version of the
//! point). Its base must be installed; it is never copied into the derived
//! look's package nor written to.
//!
//! Applied, the look in effect is worked out here ([`effective`]): the
//! base's `look.toml` with the derived look's values over it, and one folder
//! holding the base's files and the derived look's beside them (in the
//! session's runtime folder: [`compose`]). A component is put into the
//! look's tree by the shell, over its extension point's file
//! ([`Derived::components`]), once its version is checked
//! ([`check_components`]).
//!
//! Chains stop at [`MAX_DEPTH`]: a look derived from a derived look, no
//! further. A look derived from a shell look (one that runs a shell of its
//! own, such as Vitreus) may set only its base's options, its wallpaper and
//! its faces: the shell's scenes are its own, with no places nor extension
//! points.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use sha2::{Digest, Sha256};

use super::manifest::{Kind, Manifest, valid_inner_path};
use super::version::{Range, Version};
use super::{Look, find};
use crate::arrange::{Arrangement, Table};

/// How many looks a derived look may stand on: its base, and that base's
/// own base when the base is itself derived.
pub const MAX_DEPTH: usize = 2;
/// The most components a derived look may carry.
pub const MAX_COMPONENTS: usize = 16;

/// The top tables of a derived look's `look.toml`.
pub const CARRIES: [&str; 9] = [
    "look",
    "requires",
    "base",
    "style",
    "arrangement",
    "components",
    "lock",
    "greeter",
    "effects",
];

/// The tables of `[style]` a derived look may set.
pub const STYLE_CARRIES: [&str; 8] = [
    "tokens",
    "glass",
    "theme",
    "colors",
    "palette",
    "materials",
    "material_files",
    "wallpaper",
];

/// `[base]`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Base {
    /// The base look's id.
    pub id: String,
    /// The versions of it the derived look was made for (`>=1.0.0, <2.0.0`).
    pub version: String,
    /// Defaults for the base's options (`[options.KEY]` of the base).
    #[serde(default)]
    pub options: toml::Table,
}

/// `[components.NAME]`: a scene for the base's extension point `NAME`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Component {
    /// The version of the extension point it was written for.
    pub version: u32,
    /// Its file in the derived look: one `library` with the point's
    /// component, as the base's file declares it.
    pub file: String,
}

/// What a derived look is made of, once worked out.
#[derive(Debug, Clone, PartialEq)]
pub struct Derived {
    /// The looks it stands on, its own first, then its base…, each `(id,
    /// version, folder)`: the last is the base that is not derived (its
    /// folder `None` for the built-in `victi`).
    pub chain: Vec<(String, String, Option<PathBuf>)>,
    /// The kind of the look at the bottom of the chain.
    pub root_kind: Kind,
    /// Its name, as the person knows it (Settings' list).
    pub root_name: String,
    /// Its components, by extension point: `(version, the file, absolute)`;
    /// the nearest look's wins.
    pub components: BTreeMap<String, (u32, PathBuf)>,
    /// Its default arrangement (the nearest look's places over the
    /// farther's; their hidden items together).
    pub arrangement: Arrangement,
}

impl Derived {
    /// The look at the bottom of the chain: `(id, version)`.
    pub fn root(&self) -> (&str, &str) {
        let (id, v, _) = self.chain.last().expect("a chain has its base");
        (id, v)
    }
    /// The base right under the derived look: `(id, version)`.
    pub fn base(&self) -> (&str, &str) {
        let (id, v, _) = &self.chain[1];
        (id, v)
    }
    /// Every folder in the chain that holds files, its own first.
    pub fn dirs(&self) -> Vec<&Path> {
        self.chain.iter().filter_map(|(_, _, d)| d.as_deref()).collect()
    }
}

/// A derived look that cannot be applied: why, and the base to apply in
/// its place when there is one (a component written for another version of
/// its point, a base outside the range…): the person is told and keeps
/// their base.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    pub why: String,
    pub base: Option<String>,
}

impl Refused {
    fn new(why: String, base: Option<&str>) -> Refused {
        Refused {
            why,
            base: base.map(str::to_owned),
        }
    }
}

/// The manifest-only rules of a derived look (`Manifest::validate`).
pub fn validate(m: &Manifest) -> Result<(), String> {
    let derived = m.look.kind == Kind::Derived;
    let Some(b) = &m.base else {
        if derived {
            return Err("a derived look names its base: [base] id = \"…\", version = \">=1.0.0, <2.0.0\"".into());
        }
        if !m.components.is_empty() || !m.arrangement.is_empty() {
            return Err("[components] and [arrangement] are a derived look's (kind = \"derived\", [base])".into());
        }
        return Ok(());
    };
    if !derived {
        return Err("[base]: only a derived look has a base (kind = \"derived\")".into());
    }
    if !super::manifest::valid_id(&b.id) || b.id == m.look.id {
        return Err(format!("base.id \"{}\": the id of another look", b.id));
    }
    Range::parse(&b.version).map_err(|e| format!("base.version: {e}"))?;
    for k in b.options.keys() {
        if !crate::options::valid_key(k) {
            return Err(format!("base.options.{k}: not an option's name"));
        }
    }
    if !m.parts.is_empty() || m.shell.is_some() {
        return Err("a derived look replaces no part of its own: its base's are used, and its components (§11)".into());
    }
    if !m.options.is_empty() {
        return Err("a derived look has no [options] of its own: it gives its base's defaults ([base.options])".into());
    }
    if !m.suggest.is_empty() || !m.recommend.is_empty() {
        return Err("a derived look carries no [[suggest]] nor [[recommend]]: its base's are offered".into());
    }
    if m.style.motion != super::manifest::Motion::default() || m.style.fonts.icons.is_some() {
        return Err("a derived look sets no [style.motion] nor [style.fonts]: window animations are [effects]".into());
    }
    if m.components.len() > MAX_COMPONENTS {
        return Err(format!("components: at most {MAX_COMPONENTS}"));
    }
    let mut files = BTreeSet::new();
    for (name, c) in &m.components {
        if !crate::arrange::valid_name(name) {
            return Err(format!("components.{name}: not an extension point's name"));
        }
        if c.version == 0 {
            return Err(format!("components.{name}: the version of the point, from 1"));
        }
        if !valid_inner_path(&c.file) || !c.file.ends_with(".scn") {
            return Err(format!(
                "components.{name}: file \"{}\" is not a scene of the look",
                c.file
            ));
        }
        if !files.insert(c.file.clone()) {
            return Err(format!("components.{name}: \"{}\" is another component's file", c.file));
        }
    }
    let (_, notes) = Arrangement::from_table(&m.arrangement);
    if let Some(n) = notes.first() {
        return Err(format!("arrangement: {n}"));
    }
    Ok(())
}

/// The top tables of a derived look's text it may not have.
pub fn check_tables(text: &str) -> Result<(), String> {
    let t: toml::Table = toml::from_str(text).map_err(|e| format!("look.toml: {}", e.message()))?;
    for k in t.keys() {
        if !CARRIES.contains(&k.as_str()) {
            return Err(format!(
                "[{k}]: a derived look carries only {} (§11)",
                CARRIES.join(", ")
            ));
        }
    }
    if let Some(s) = t.get("style").and_then(toml::Value::as_table) {
        for k in s.keys() {
            if !STYLE_CARRIES.contains(&k.as_str()) {
                return Err(format!(
                    "style.{k}: a derived look sets only {} of [style]",
                    STYLE_CARRIES.join(", ")
                ));
            }
        }
    }
    Ok(())
}

fn read_table(dir: Option<&Path>, builtin: &str) -> Result<toml::Table, String> {
    let text = match dir {
        Some(d) => fs::read_to_string(d.join("look.toml")).map_err(|e| format!("{}: {e}", d.display()))?,
        None => builtin.to_owned(),
    };
    toml::from_str(&text).map_err(|e| format!("look.toml: {}", e.message()))
}

/// The built-in `victi` look's text (it has no folder).
const BUILTIN: &str =
    "[look]\nid = \"victi\"\nname = \"VictiDE\"\nversion = \"1.0.0\"\nauthor = \"VictiDE\"\nkind = \"style\"\n";

fn merge_tables(into: &mut toml::Table, over: &toml::Table) {
    for (k, v) in over {
        match (into.get_mut(k), v) {
            (Some(toml::Value::Table(a)), toml::Value::Table(b)) => merge_tables(a, b),
            _ => {
                into.insert(k.clone(), v.clone());
            }
        }
    }
}

/// The derived look's values over its base's `look.toml` (`base`, a table):
/// the look's own `[look]` (the kind its base's), its `[style]` over the
/// base's, its faces and effects in place of the base's, its option defaults
/// written into the base's options.
pub fn merge(base: &mut toml::Table, derived: &toml::Table, base_name: &str) -> Result<(), String> {
    let kind = base
        .get("look")
        .and_then(|l| l.get("kind"))
        .cloned()
        .ok_or("the base's look.toml has no kind")?;
    if let Some(toml::Value::Table(look)) = derived.get("look") {
        let mut look = look.clone();
        look.insert("kind".into(), kind);
        base.insert("look".into(), toml::Value::Table(look));
    }
    if let Some(r) = derived.get("requires") {
        base.insert("requires".into(), r.clone());
    }
    if let Some(toml::Value::Table(s)) = derived.get("style") {
        match base.get_mut("style") {
            Some(toml::Value::Table(b)) => merge_tables(b, s),
            _ => {
                base.insert("style".into(), toml::Value::Table(s.clone()));
            }
        }
    }
    for face in ["lock", "greeter"] {
        if let Some(f) = derived.get(face) {
            base.insert(face.into(), f.clone());
        }
    }
    if let Some(toml::Value::Table(fx)) = derived.get("effects") {
        let e = base
            .entry("effects")
            .or_insert_with(|| toml::Value::Table(toml::Table::new()));
        if let Some(e) = e.as_table_mut() {
            for (hook, v) in fx {
                e.insert(hook.clone(), v.clone());
            }
        }
    }
    if let Some(defaults) = derived
        .get("base")
        .and_then(|b| b.get("options"))
        .and_then(toml::Value::as_table)
    {
        for (k, v) in defaults {
            let spec = base
                .get_mut("options")
                .and_then(|o| o.get_mut(k))
                .and_then(toml::Value::as_table_mut)
                .ok_or_else(|| format!("base.options.{k}: {base_name} has no option \"{k}\""))?;
            spec.insert("default".into(), v.clone());
        }
    }
    for k in ["base", "components", "arrangement"] {
        base.remove(k);
    }
    Ok(())
}

/// Works out a derived look: its chain of bases (found by `find`), the
/// look in effect as `look.toml` text, and what the shell puts in.
pub fn resolve(l: &Look, find: &dyn Fn(&str) -> Result<Look, String>) -> Result<(String, Derived), Refused> {
    let mut chain: Vec<Look> = vec![l.clone()];
    loop {
        let top = chain.last().expect("one at least");
        let Some(b) = &top.manifest.base else { break };
        if chain.len() > MAX_DEPTH {
            return Err(Refused::new(
                format!(
                    "{} stands on more than {MAX_DEPTH} looks ({}): a derived look's base may itself be derived once, no further",
                    l.manifest.look.name,
                    chain.iter().map(|c| c.id().to_owned()).collect::<Vec<_>>().join(" → ")
                ),
                None,
            ));
        }
        let base = find(&b.id).map_err(|e| {
            Refused::new(
                format!(
                    "{} is made on the look \"{}\", which is not installed ({e}): install it first",
                    top.manifest.look.name, b.id
                ),
                None,
            )
        })?;
        let range = Range::parse(&b.version).map_err(|e| Refused::new(e, None))?;
        let v = Version::parse(&base.manifest.look.version, false).unwrap_or(Version(0, 0, 0));
        if !range.holds(v) {
            return Err(Refused::new(
                format!(
                    "{} was made for {} {} and {} {v} is installed: it needs a package of {} made for this {}",
                    top.manifest.look.name,
                    base.manifest.look.name,
                    b.version,
                    base.manifest.look.name,
                    top.manifest.look.name,
                    base.manifest.look.name
                ),
                Some(&b.id),
            ));
        }
        if chain.iter().any(|c| c.id() == base.id()) {
            return Err(Refused::new(
                format!("{}: its bases go round", l.manifest.look.name),
                None,
            ));
        }
        chain.push(base);
    }
    let root = chain.last().expect("the base");
    let root_kind = root.manifest.look.kind;
    let base_id = chain[1].id().to_owned();
    let refuse = |why: String| Refused::new(why, Some(&base_id));
    if root_kind == Kind::Shell {
        for d in &chain[..chain.len() - 1] {
            let m = &d.manifest;
            let s = &m.style;
            let only_wallpaper = s.tokens.is_empty()
                && s.glass.is_empty()
                && s.theme.is_empty()
                && s.materials.is_empty()
                && s.colors.is_empty()
                && s.palette.is_empty()
                && s.material_files.is_empty();
            if !only_wallpaper || !m.effects.is_empty() || !m.components.is_empty() || !m.arrangement.is_empty() {
                return Err(refuse(format!(
                    "{} is made on {}, which runs a shell of its own: a look derived from it sets only its options, its wallpaper and its faces",
                    m.look.name, root.manifest.look.name
                )));
            }
        }
    }
    // The text in effect: the root's, then each derived look over it.
    let mut text = read_table(root.dir.as_deref(), BUILTIN).map_err(&refuse)?;
    let mut components: BTreeMap<String, (u32, PathBuf)> = BTreeMap::new();
    let mut arrangement = Arrangement::default();
    for (i, d) in chain[..chain.len() - 1].iter().enumerate().rev() {
        let dir = d
            .dir
            .as_deref()
            .ok_or_else(|| refuse("a derived look without a folder".into()))?;
        let own = read_table(Some(dir), "").map_err(&refuse)?;
        let below = chain[i + 1].manifest.look.name.clone();
        merge(&mut text, &own, &below).map_err(&refuse)?;
        for (name, c) in &d.manifest.components {
            components.insert(name.clone(), (c.version, dir.join(&c.file)));
        }
        let (a, _) = Arrangement::from_table(&d.manifest.arrangement);
        for (place, items) in a.places {
            arrangement.places.insert(place, items);
        }
        for h in a.hidden {
            if !arrangement.hidden.contains(&h) {
                arrangement.hidden.push(h);
            }
        }
    }
    let merged = toml::to_string(&text).map_err(|e| refuse(e.to_string()))?;
    Manifest::parse(&merged).map_err(|e| {
        refuse(format!(
            "{} over {}: {e}",
            l.manifest.look.name, root.manifest.look.name
        ))
    })?;
    let derived = Derived {
        chain: chain
            .iter()
            .map(|c| (c.id().to_owned(), c.manifest.look.version.clone(), c.dir.clone()))
            .collect(),
        root_kind,
        root_name: root.manifest.look.name.clone(),
        components,
        arrangement,
    };
    Ok((merged, derived))
}

/// Whether each component of a derived look is for one of its base's
/// extension points (`table`, the places in effect under the base), written
/// for the version the base has.
pub fn check_components(name: &str, d: &Derived, table: &Table) -> Result<(), String> {
    let (base, version) = (&d.root_name, d.root().1);
    for (point, (v, _)) in &d.components {
        let Some(x) = table.extension(point) else {
            return Err(format!(
                "{name} draws \"{point}\" its own way, and {base} {version} has no such extension point"
            ));
        };
        if x.version != *v {
            return Err(format!(
                "{name} draws {} its own way for version {v} of that extension point, and {base} {version} has version {}: it needs a package of {name} made for it",
                x.label.to_lowercase(),
                x.version
            ));
        }
    }
    Ok(())
}

/// Every file of a folder, relative, in path order (the look's own folder:
/// what `scan::walk` reads; previews are left out).
fn files_of(dir: &Path) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut stack = vec![PathBuf::new()];
    while let Some(rel) = stack.pop() {
        let rd = fs::read_dir(dir.join(&rel)).map_err(|e| format!("{}: {e}", dir.join(&rel).display()))?;
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let p = rel.join(&name);
            let ft = e.file_type().map_err(|err| err.to_string())?;
            if ft.is_dir() {
                if !(rel.as_os_str().is_empty() && name == "previews") {
                    stack.push(p);
                }
            } else if ft.is_file() {
                let rel = p.to_string_lossy().into_owned();
                // An installed look's own record (files.sha256, its
                // signature) is its package's, not the composite's.
                if !crate::package::is_package_file(&rel) {
                    out.push(rel);
                }
            }
        }
    }
    out.sort();
    Ok(out)
}

/// Puts a derived look's folder in effect together in `root` (the
/// session's runtime folder): `root/HASH/ID/`, the base's files and each
/// derived look's (not its components, which go into the tree), with the
/// `look.toml` in effect. Made once for each content; a file that two of
/// them both have is refused (a derived look names its own files apart).
pub fn compose(l: &Look, merged: &str, d: &Derived, root: &Path) -> Result<PathBuf, String> {
    let mut plan: Vec<(String, PathBuf)> = Vec::new();
    let mut whose: BTreeMap<String, String> = BTreeMap::new();
    for (id, _, dir) in d.chain.iter().rev() {
        let Some(dir) = dir else { continue };
        let skip: BTreeSet<PathBuf> = d.components.values().map(|(_, f)| f.clone()).collect();
        for rel in files_of(dir)? {
            if rel == "look.toml" || skip.contains(&dir.join(&rel)) {
                continue;
            }
            if rel == crate::arrange::FILE && id == l.id() {
                return Err(format!(
                    "{}: a derived look arranges its base's places ([arrangement]), it declares none",
                    crate::arrange::FILE
                ));
            }
            if let Some(other) = whose.get(&rel) {
                return Err(format!(
                    "{rel} is a file of {other} and of {id}: a derived look names its files apart from its base's"
                ));
            }
            whose.insert(rel.clone(), id.clone());
            plan.push((rel.clone(), dir.join(&rel)));
        }
    }
    let mut h = Sha256::new();
    h.update(merged.as_bytes());
    for (rel, src) in &plan {
        h.update(rel.as_bytes());
        h.update([0]);
        h.update(src.to_string_lossy().as_bytes());
        h.update([0]);
        let m = fs::metadata(src).map_err(|e| format!("{}: {e}", src.display()))?;
        h.update(m.len().to_le_bytes());
        // What is small is read whole (a scene or places.toml rewritten
        // within the same tick of the clock and of the same size is still
        // new); a picture or a font is known by its size and time.
        if m.len() <= 1 << 20 {
            h.update(fs::read(src).map_err(|e| format!("{}: {e}", src.display()))?);
        } else if let Ok(t) = m.modified()
            && let Ok(t) = t.duration_since(std::time::UNIX_EPOCH)
        {
            h.update(t.as_nanos().to_le_bytes());
        }
    }
    let key = crate::package::hex(&h.finalize())[..16].to_owned();
    let dest = root.join(&key).join(l.id());
    if dest.join("look.toml").is_file() {
        return Ok(dest);
    }
    let tmp = root.join(format!("{key}.new-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    let made = (|| -> Result<(), String> {
        let into = tmp.join(l.id());
        for (rel, src) in &plan {
            let to = into.join(rel);
            if let Some(p) = to.parent() {
                fs::create_dir_all(p).map_err(|e| format!("{}: {e}", p.display()))?;
            }
            fs::copy(src, &to).map_err(|e| format!("{}: {e}", src.display()))?;
        }
        fs::create_dir_all(&into).map_err(|e| e.to_string())?;
        fs::write(into.join("look.toml"), merged).map_err(|e| e.to_string())?;
        Ok(())
    })();
    if let Err(e) = made {
        let _ = fs::remove_dir_all(&tmp);
        return Err(e);
    }
    match fs::rename(&tmp, root.join(&key)) {
        Ok(()) => Ok(dest),
        // Another process made the same one first.
        Err(_) if dest.join("look.toml").is_file() => {
            let _ = fs::remove_dir_all(&tmp);
            Ok(dest)
        }
        Err(e) => {
            let _ = fs::remove_dir_all(&tmp);
            Err(format!("{}: {e}", root.join(&key).display()))
        }
    }
}

/// Where derived looks in effect are put together: the session's runtime
/// folder (`$XDG_RUNTIME_DIR/victi/derived`), or `VICTI_DERIVED_DIR`.
pub fn compose_root() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("VICTI_DERIVED_DIR").filter(|d| !d.is_empty()) {
        return Some(d.into());
    }
    std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|d| !d.is_empty())
        .map(|d| PathBuf::from(d).join("victi/derived"))
}

/// The look in effect for a derived look: its base's with its own values
/// over them, in one folder ([`compose`]); any other look as it is.
pub fn effective(l: &Look) -> Result<Look, Refused> {
    if l.manifest.look.kind != Kind::Derived {
        return Ok(l.clone());
    }
    let (merged, d) = resolve(l, &find)?;
    let root = compose_root().ok_or_else(|| {
        Refused::new(
            "no runtime folder for the look in effect".into(),
            d.chain.get(1).map(|c| c.0.as_str()),
        )
    })?;
    fs::create_dir_all(&root).map_err(|e| Refused::new(format!("{}: {e}", root.display()), None))?;
    let base = d.base().0.to_owned();
    let dir = compose(l, &merged, &d, &root).map_err(|e| Refused::new(e, Some(&base)))?;
    let manifest = Manifest::parse(&merged).map_err(|e| Refused::new(e, Some(&base)))?;
    Ok(Look {
        manifest,
        dir: Some(dir),
        origin: l.origin,
        derived: Some(Box::new(d)),
    })
}

/// A look by id as it is in effect: a derived look worked out over its
/// base, or its base when it cannot be (what the lock and Settings show
/// while the shell says why).
pub fn find_effective(id: &str) -> Result<Look, String> {
    let l = find(id)?;
    match effective(&l) {
        Ok(e) => Ok(e),
        Err(r) => match r.base {
            Some(b) => find(&b).and_then(|b| effective(&b).map_err(|e| e.why)),
            None => Err(r.why),
        },
    }
}

#[cfg(test)]
mod tests;
