//! What a look's folder holds and what it asks for (victi-session's
//! docs/looks.md, §4): the rules of its kind, the programs its logic runs,
//! its network use, and the hash approvals are kept by.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use super::manifest::{Kind, Manifest, never_service};

/// The largest file of a look, and all of them together.
pub const MAX_FILE: u64 = 16 * 1024 * 1024;
pub const MAX_TOTAL: u64 = 64 * 1024 * 1024;
pub const MAX_ENTRIES: usize = 4096;
/// A shader, as limen takes it.
pub const MAX_SHADER: u64 = 64 * 1024;

/// Programs known to reach the network.
pub const NETWORK_PROGRAMS: [&str; 13] = [
    "curl", "wget", "aria2c", "nc", "ncat", "ssh", "scp", "sftp", "rsync", "git", "http", "xh", "yt-dlp",
];
/// Interpreters: run bare, they can do anything the person can.
pub const INTERPRETERS: [&str; 11] = [
    "sh", "bash", "zsh", "fish", "dash", "python", "python3", "lua", "node", "perl", "ruby",
];

pub use crate::package::{Entry, content_hash, hex, is_package_file, sha256_file};

/// A look's caps.
pub const CAPS: crate::package::Caps = crate::package::Caps {
    file: MAX_FILE,
    total: MAX_TOTAL,
    entries: MAX_ENTRIES,
    what: "look",
};

/// The files of a look's folder, in path order. Refuses links, special
/// files, names that are not plain, and anything past the caps.
pub fn walk(dir: &Path) -> Result<Vec<Entry>, String> {
    crate::package::walk(dir, &CAPS)
}

/// What a file is, by its name and its first bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Manifest,
    Picture,
    Font,
    Shader,
    Text,
    Scene,
    Logic,
    Other,
}

fn ext(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default()
}

/// Reads the first bytes of a file to tell its kind; a name that says a
/// picture or a font must be one.
pub fn file_kind(dir: &Path, e: &Entry) -> Result<FileKind, String> {
    let name = e.path.rsplit('/').next().unwrap_or(&e.path);
    let ext = ext(&e.path);
    let mut head = [0u8; 16];
    let n = fs::File::open(dir.join(&e.path))
        .and_then(|mut f| f.read(&mut head))
        .map_err(|err| format!("{}: {err}", e.path))?;
    let head = &head[..n];
    let kind = match ext.as_str() {
        _ if e.path == "look.toml" => FileKind::Manifest,
        "png" | "jpg" | "jpeg" | "webp" => {
            let ok = head.starts_with(b"\x89PNG\r\n\x1a\n")
                || head.starts_with(&[0xff, 0xd8, 0xff])
                || (head.len() >= 12 && &head[..4] == b"RIFF" && &head[8..12] == b"WEBP");
            if !ok {
                return Err(format!("{}: named a picture but is not a PNG, JPEG or WebP", e.path));
            }
            FileKind::Picture
        }
        "svg" => FileKind::Picture,
        "ttf" | "otf" => {
            let ok = head.starts_with(&[0, 1, 0, 0]) || head.starts_with(b"OTTO") || head.starts_with(b"true");
            if !ok {
                return Err(format!(
                    "{}: named a font but is not a TrueType or OpenType font",
                    e.path
                ));
            }
            FileKind::Font
        }
        "wgsl" => FileKind::Shader,
        "md" | "txt" => FileKind::Text,
        "scn" | "plm" => FileKind::Scene,
        "luau" | "lua" => FileKind::Logic,
        "" if matches!(
            name,
            "README" | "LICENSE" | "LICENCE" | "COPYING" | "AUTHORS" | "NOTICE"
        ) =>
        {
            FileKind::Text
        }
        _ => FileKind::Other,
    };
    Ok(kind)
}

/// Programs a part or a shell may run and what it reaches.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Asks {
    /// Services, by part (`shell` for a shell look): declared by the
    /// manifest, and found in the scenes (always within the declared).
    pub services: BTreeMap<String, BTreeSet<String>>,
    /// Programs the logic runs: the manifest's `run`, the scenes' `run:`
    /// lines and the literal targets of `run(...)`/`spawn(...)` in Luau.
    pub programs: BTreeSet<String>,
    /// Of those, the ones known to reach the network.
    pub network_programs: BTreeSet<String>,
    /// Of those, interpreters run bare: anything is possible.
    pub interpreters: BTreeSet<String>,
    /// The shell's own programs (`bin/…` with the executable bit).
    pub bin: BTreeSet<String>,
    /// The manifest says it uses the network (or a part does).
    pub network_declared: bool,
    /// A shell that changes VictiDE's settings (`[shell] settings = true`).
    pub settings: bool,
    /// A shell's optional programs (`[shell.optional]`): run where installed.
    pub optional: BTreeSet<String>,
    /// Its logic runs a program whose name is worked out as it runs.
    pub unknown_run: bool,
    /// A derived look's components: the extension points of its base it
    /// draws its own way.
    pub components: BTreeSet<String>,
}

impl Asks {
    pub fn network(&self) -> bool {
        self.network_declared || !self.network_programs.is_empty()
    }

    /// Nothing at all: a style.
    pub fn is_empty(&self) -> bool {
        self.services.values().all(BTreeSet::is_empty)
            && self.programs.is_empty()
            && self.bin.is_empty()
            && !self.network()
    }

    /// One line per thing asked, stable: what approvals keep and compare.
    pub fn lines(&self) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        for (part, s) in &self.services {
            for x in s {
                out.insert(format!("service {part} {x}"));
            }
        }
        for p in &self.programs {
            out.insert(format!("run {p}"));
        }
        for b in &self.bin {
            out.insert(format!("bin {b}"));
        }
        if self.network() {
            out.insert("network".to_owned());
        }
        // (Approvals' form 2: crate::approvals::FORM.)
        if self.settings {
            out.insert("settings".to_owned());
        }
        for p in &self.optional {
            out.insert(format!("optional {p}"));
        }
        if self.unknown_run {
            out.insert("run ?".to_owned());
        }
        for c in &self.components {
            out.insert(format!("component {c}"));
        }
        out
    }

    /// The same asks, said for a person, one per line.
    pub fn describe(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (part, s) in &self.services {
            if !s.is_empty() {
                out.push(format!(
                    "{part}: uses {}",
                    s.iter().cloned().collect::<Vec<_>>().join(", ")
                ));
            }
        }
        for p in &self.programs {
            let note = if self.interpreters.contains(p) {
                " (an interpreter: can do anything you can)"
            } else if self.network_programs.contains(p) {
                " (reaches the network)"
            } else {
                ""
            };
            out.push(format!("runs {p}{note}"));
        }
        if !self.bin.is_empty() {
            out.push(format!(
                "this look runs its own programs with your rights: {}",
                self.bin.iter().cloned().collect::<Vec<_>>().join(", ")
            ));
        }
        if self.network() {
            out.push("uses the network".to_owned());
        }
        if self.unknown_run {
            out.push(describe_line("run ?"));
        }
        if self.settings {
            out.push(describe_line("settings"));
        }
        for p in &self.optional {
            out.push(describe_line(&format!("optional {p}")));
        }
        for c in &self.components {
            out.push(describe_line(&format!("component {c}")));
        }
        out
    }
}

/// One of [`Asks::lines`], said for a person (what an update added, in
/// Settings and `victi-look`).
pub fn describe_line(line: &str) -> String {
    let (kind, rest) = line.split_once(' ').unwrap_or((line, ""));
    match (kind, rest) {
        ("service", r) => match r.split_once(' ') {
            Some((part, x)) => format!("{part}: uses {x}"),
            None => format!("uses {r}"),
        },
        ("run", "?") => "runs programs whose names are worked out as it runs".to_owned(),
        ("run", p) => format!("runs {p}"),
        ("bin", b) => format!("runs its own program {b} with your rights"),
        ("network", _) => "uses the network".to_owned(),
        ("settings", _) => "changes VictiDE's settings".to_owned(),
        ("optional", p) => format!("runs {p} where it is installed"),
        ("component", c) => format!("draws its base's {} its own way", c.replace('_', " ")),
        _ => line.to_owned(),
    }
}

/// The quoted strings of a scene's `permissions { … }` blocks, by key
/// (`services`, `run`, `env`).
pub fn scene_permissions(text: &str) -> BTreeMap<String, BTreeSet<String>> {
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut rest = text;
    while let Some(at) = find_word(rest, "permissions") {
        let after = &rest[at + "permissions".len()..];
        let Some(open) = after.find('{') else { break };
        if !after[..open].trim().is_empty() {
            rest = after;
            continue;
        }
        let body_start = open + 1;
        let Some(close) = after[body_start..].find('}') else {
            break;
        };
        let body = &after[body_start..body_start + close];
        for stmt in body.split([';', '\n']) {
            let stmt = strip_comment(stmt);
            let Some((key, values)) = stmt.split_once(':') else {
                continue;
            };
            let key = key.trim().to_owned();
            for v in quoted(values) {
                out.entry(key.clone()).or_default().insert(v);
            }
        }
        rest = &after[body_start + close..];
    }
    out
}

fn strip_comment(s: &str) -> &str {
    s.find("//").map_or(s, |i| &s[..i])
}

fn find_word(hay: &str, word: &str) -> Option<usize> {
    let b = hay.as_bytes();
    let mut from = 0;
    while let Some(i) = hay[from..].find(word) {
        let at = from + i;
        let before_ok = at == 0 || !(b[at - 1].is_ascii_alphanumeric() || b[at - 1] == b'_' || b[at - 1] == b'.');
        let end = at + word.len();
        let after_ok = end >= b.len() || !(b[end].is_ascii_alphanumeric() || b[end] == b'_');
        if before_ok && after_ok {
            return Some(at);
        }
        from = end;
    }
    None
}

/// The double- or single-quoted strings of `s`, in order. A backslash
/// keeps the character after it (`"say \"hi\""` is `say "hi"`).
fn quoted(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = s.char_indices();
    while let Some((_, c)) = chars.next() {
        if c == '"' || c == '\'' {
            let mut v = String::new();
            while let Some((_, d)) = chars.next() {
                if d == '\\' {
                    if let Some((_, e)) = chars.next() {
                        v.push(e);
                    }
                    continue;
                }
                if d == c {
                    break;
                }
                v.push(d);
            }
            out.push(v);
        }
    }
    out
}

/// The programs a command line given as one text names: its first word,
/// after any `NAME=value` in front, when it is a program's name or path;
/// and `sh` when the line needs a shell to mean anything (`$…`, `;`, `|`,
/// `&&`, a redirection, `NAME=value` in front): a shell runs it, and a
/// shell can run anything.
pub fn line_programs(line: &str) -> Vec<String> {
    const SHELL: [char; 12] = ['$', ';', '|', '&', '>', '<', '`', '(', ')', '\n', '*', '?'];
    let mut out = Vec::new();
    let mut words = line.split_whitespace().peekable();
    let mut assigned = false;
    let mut lost = false;
    while let Some(w) = words.peek() {
        let Some((name, value)) = w.split_once('=') else { break };
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            break;
        }
        assigned = true;
        // A value that a shell works out (`t=$(command -v …)`) or that is
        // quoted across words: where the program's name starts is not
        // known without one.
        let quotes = value.matches(['"', '\'']).count();
        if value.contains("$(") || value.contains('`') || quotes % 2 == 1 {
            lost = true;
            break;
        }
        words.next();
    }
    if !lost
        && let Some(first) = words.next()
        && first
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric() || c == '/' || c == '.' || c == '_')
        && first
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '-' | '+'))
    {
        out.push(program_name(first));
    }
    if assigned || line.contains(SHELL) || out.is_empty() {
        out.push("sh".to_owned());
    }
    out
}

/// The literal programs Luau starts: `run("prog", …)`, `spawn('prog' …)`.
/// A call whose first argument is not a literal is said as `?`.
pub fn luau_targets(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for word in ["run", "spawn"] {
        let mut rest = text;
        while let Some(at) = find_word(rest, word) {
            let after = rest[at + word.len()..].trim_start();
            rest = &rest[at + word.len()..];
            let Some(args) = after.strip_prefix('(') else { continue };
            let args = args.trim_start();
            match quoted(args.split(',').next().unwrap_or("")).first() {
                // One word: the program. Several: a command line, which
                // may be a shell's (`spawn('t=$(command -v foot); …')`).
                Some(v) if args.starts_with('"') || args.starts_with('\'') => {
                    if v.split_whitespace().count() == 1 {
                        out.insert(v.trim().to_owned());
                    } else if !v.trim().is_empty() {
                        out.extend(line_programs(v));
                    }
                }
                _ => {
                    out.insert("?".to_owned());
                }
            }
        }
    }
    out
}

/// Network programs a text names as whole words (a script of `bin/`).
pub fn named_network_programs(text: &str) -> BTreeSet<String> {
    NETWORK_PROGRAMS
        .iter()
        .filter(|p| find_word(text, p).is_some())
        .map(|p| (*p).to_owned())
        .collect()
}

/// The program a command names (its file name for a path).
pub fn program_name(cmd: &str) -> String {
    let first = cmd.split_whitespace().next().unwrap_or(cmd);
    first.rsplit('/').next().unwrap_or(first).to_owned()
}

/// Everything a folder is found to hold, checked against its manifest.
#[derive(Debug, Clone)]
pub struct Findings {
    pub entries: Vec<Entry>,
    pub hash: String,
    pub asks: Asks,
    /// Warnings a person should see (never a reason to refuse).
    pub notes: Vec<String>,
}

/// Checks a look's folder against its manifest: the files it names exist,
/// the rules of its kind hold, and what it asks for is all declared.
pub fn check_dir(dir: &Path, m: &Manifest) -> Result<Findings, String> {
    let entries = walk(dir)?;
    let has = |p: &str| entries.iter().any(|e| e.path == p);
    let named: Vec<(String, &str)> = {
        let s = &m.style;
        let mut v: Vec<(String, &str)> = Vec::new();
        for p in &m.look.previews {
            v.push(("look.previews".into(), p));
        }
        for (k, p) in s.motion.shaders() {
            v.push((format!("style.motion.{k}"), p));
        }
        if let Some(p) = &s.fonts.icons {
            v.push(("style.fonts.icons".into(), p));
        }
        if let Some(p) = &s.wallpaper {
            v.push(("style.wallpaper".into(), p));
        }
        for p in &s.material_files {
            v.push(("style.material_files".into(), p));
        }
        for (n, part) in &m.parts {
            v.push((format!("parts.{n}.scene"), &part.scene));
        }
        if let Some(sh) = &m.shell {
            v.push(("shell.entry".into(), &sh.entry));
            for p in &sh.satellites {
                v.push(("shell.satellites".into(), p));
            }
        }
        if let Some(p) = &m.lock.face {
            v.push(("lock.face".into(), p));
        }
        if let Some(p) = &m.greeter.face {
            v.push(("greeter.face".into(), p));
        }
        v
    };
    for (what, p) in &named {
        if !has(p) {
            return Err(format!("{what}: \"{p}\" is not in the look"));
        }
    }
    let faces: BTreeSet<&str> = [&m.lock.face, &m.greeter.face]
        .into_iter()
        .flatten()
        .map(String::as_str)
        .collect();
    let face_dirs: Vec<String> = faces
        .iter()
        .map(|f| f.rsplit_once('/').map(|(d, _)| format!("{d}/")).unwrap_or_default())
        .collect();
    let mut asks = Asks::default();
    let mut notes = Vec::new();
    for e in &entries {
        let kind = file_kind(dir, e)?;
        if e.executable {
            let allowed = m.look.kind == Kind::Shell && e.path.starts_with("bin/");
            if !allowed {
                return Err(format!(
                    "{}: an executable file (only a shell look may carry programs, in its bin/)",
                    e.path
                ));
            }
        }
        if kind == FileKind::Shader && e.size > MAX_SHADER {
            return Err(format!("{}: a shader larger than 64 KiB", e.path));
        }
        if matches!(
            kind,
            FileKind::Text | FileKind::Shader | FileKind::Scene | FileKind::Logic | FileKind::Manifest
        ) {
            let bytes = fs::read(dir.join(&e.path)).map_err(|err| format!("{}: {err}", e.path))?;
            if std::str::from_utf8(&bytes).is_err() || bytes.contains(&0) {
                return Err(format!("{}: not UTF-8 text", e.path));
            }
        }
        match m.look.kind {
            Kind::Style => match kind {
                FileKind::Manifest | FileKind::Picture | FileKind::Font | FileKind::Shader | FileKind::Text => {
                    if kind == FileKind::Picture && ext(&e.path) == "svg" {
                        return Err(format!("{}: a style carries PNG, JPEG or WebP pictures", e.path));
                    }
                }
                FileKind::Scene => {
                    let in_face = faces.contains(e.path.as_str())
                        || face_dirs
                            .iter()
                            .any(|d| !d.is_empty() && e.path.starts_with(d.as_str()));
                    if !in_face {
                        return Err(format!(
                            "{}: a scene in a style look (a style holds no scenes but its faces)",
                            e.path
                        ));
                    }
                }
                FileKind::Logic => {
                    return Err(format!("{}: logic in a style look (a style holds no logic)", e.path));
                }
                FileKind::Other => {
                    if !is_package_file(&e.path) {
                        return Err(format!("{}: a file a style look may not carry", e.path));
                    }
                }
            },
            // What a derived look carries (super::derived): a style's files,
            // its faces, and its components, which are scenes alone.
            Kind::Derived => match kind {
                FileKind::Manifest | FileKind::Picture | FileKind::Font | FileKind::Shader | FileKind::Text => {
                    if kind == FileKind::Picture && ext(&e.path) == "svg" {
                        return Err(format!("{}: a derived look carries PNG, JPEG or WebP pictures", e.path));
                    }
                }
                FileKind::Scene => {
                    let in_face = faces.contains(e.path.as_str())
                        || face_dirs
                            .iter()
                            .any(|d| !d.is_empty() && e.path.starts_with(d.as_str()));
                    let component = m.components.values().any(|c| c.file == e.path);
                    if !in_face && !component {
                        return Err(format!(
                            "{}: a scene in a derived look that is neither a face nor a component ([components.NAME] file)",
                            e.path
                        ));
                    }
                    if component {
                        let text = fs::read_to_string(dir.join(&e.path)).map_err(|err| err.to_string())?;
                        check_component(&text, &e.path)?;
                    }
                }
                FileKind::Logic => {
                    return Err(format!(
                        "{}: logic in a derived look (its components are scenes alone)",
                        e.path
                    ));
                }
                FileKind::Other => {
                    if !is_package_file(&e.path) {
                        return Err(format!("{}: a file a derived look may not carry", e.path));
                    }
                }
            },
            Kind::Parts | Kind::Shell => {}
        }
    }
    if m.look.kind == Kind::Derived {
        let text = fs::read_to_string(dir.join("look.toml")).map_err(|e| format!("look.toml: {e}"))?;
        super::derived::check_tables(&text)?;
        for (name, c) in &m.components {
            if !has(&c.file) {
                return Err(format!("components.{name}: \"{}\" is not in the look", c.file));
            }
            asks.components.insert(name.clone());
        }
    }
    // A face: its folder whole, as the lock and the login screen check it
    // again when they load it (look/face.rs).
    for which in [super::manifest::FaceOf::Lock, super::manifest::FaceOf::Greeter] {
        if let Some((face, how)) = m.face_of(which) {
            super::face::check_declared(dir, face, how)?;
        }
    }
    // Its places and items (crate::arrange): a parts look's, for the parts
    // it replaces. A shell look in compatibility mode arranges its own
    // shell; a style look keeps VictiDE's places.
    if has(crate::arrange::FILE) {
        if m.look.kind != Kind::Parts {
            return Err(format!(
                "{}: only a parts look declares places (a style look keeps VictiDE's; a shell look's own shell is not arranged by VictiDE)",
                crate::arrange::FILE
            ));
        }
        let parts: Vec<String> = m.parts.keys().cloned().collect();
        let text = fs::read_to_string(dir.join(crate::arrange::FILE)).map_err(|e| e.to_string())?;
        let t = crate::arrange::Table::parse(&text, &crate::arrange::Owner::Look { parts: &parts })?;
        for x in &t.extensions {
            if !has(&x.file) {
                return Err(format!(
                    "{}: extension \"{}\": \"{}\" is not in the look",
                    crate::arrange::FILE,
                    x.id,
                    x.file
                ));
            }
        }
    }
    // What parts and shells ask.
    let mut declared_run: BTreeSet<String> = BTreeSet::new();
    let mut scopes: Vec<(String, String, BTreeSet<String>, bool)> = Vec::new();
    for (name, part) in &m.parts {
        let root = part
            .scene
            .rsplit_once('/')
            .map(|(d, _)| format!("{d}/"))
            .unwrap_or_default();
        scopes.push((
            name.clone(),
            root,
            part.services.iter().cloned().collect(),
            part.network,
        ));
        declared_run.extend(part.run.iter().map(|r| program_name(r)));
    }
    if let Some(sh) = &m.shell {
        scopes.push((
            "shell".into(),
            String::new(),
            sh.services.iter().cloned().collect(),
            sh.network,
        ));
        declared_run.extend(sh.run.iter().map(|r| program_name(r)));
        for cmd in sh
            .autostart
            .iter()
            .chain(sh.msg.values())
            .chain(std::iter::once(&sh.wallpaper))
        {
            if let Some(p) = cmd.first()
                && !p.starts_with("bin/")
            {
                declared_run.insert(program_name(p));
            }
        }
    }
    for (scope, root, declared, network) in &scopes {
        asks.network_declared |= *network;
        let mut found: BTreeSet<String> = BTreeSet::new();
        for e in entries.iter().filter(|e| e.path.starts_with(root.as_str())) {
            match file_kind(dir, e)? {
                FileKind::Scene => {
                    let text = fs::read_to_string(dir.join(&e.path)).map_err(|err| err.to_string())?;
                    let perms = scene_permissions(&text);
                    for s in perms.get("services").into_iter().flatten() {
                        if let Some(why) = never_service(s) {
                            return Err(format!("{}: asks for \"{s}\", never granted to a look ({why})", e.path));
                        }
                        if !declared.contains(s) {
                            return Err(format!(
                                "{}: asks for the service \"{s}\", which [{}] does not declare",
                                e.path,
                                if scope == "shell" {
                                    "shell".to_owned()
                                } else {
                                    format!("parts.{scope}")
                                }
                            ));
                        }
                        found.insert(s.clone());
                    }
                    for r in perms.get("run").into_iter().flatten() {
                        let p = program_name(r);
                        if !declared_run.contains(&p) {
                            return Err(format!(
                                "{}: may run \"{p}\", which the manifest's run does not declare",
                                e.path
                            ));
                        }
                        asks.programs.insert(p);
                    }
                }
                FileKind::Logic => {
                    let text = fs::read_to_string(dir.join(&e.path)).map_err(|err| err.to_string())?;
                    for t in luau_targets(&text) {
                        if t == "?" {
                            asks.unknown_run = true;
                            notes.push(format!(
                                "{}: runs a program whose name is worked out as it runs",
                                e.path
                            ));
                        } else {
                            asks.programs.insert(program_name(&t));
                        }
                    }
                }
                _ => {}
            }
        }
        asks.services.insert(scope.clone(), declared.clone());
        let _ = found;
    }
    asks.programs.extend(declared_run);
    if let Some(sh) = &m.shell {
        asks.settings = sh.settings;
        asks.optional = sh.optional.keys().cloned().collect();
    }
    if m.look.kind == Kind::Shell {
        for e in entries.iter().filter(|e| e.path.starts_with("bin/")) {
            asks.bin.insert(e.path.clone());
            if let Ok(text) = fs::read(dir.join(&e.path)) {
                if text.starts_with(b"\x7fELF") {
                    notes.push(format!(
                        "{}: a compiled program: what it reaches cannot be read from it",
                        e.path
                    ));
                } else {
                    asks.network_programs
                        .extend(named_network_programs(&String::from_utf8_lossy(&text)));
                }
            }
        }
    }
    for p in &asks.programs {
        if NETWORK_PROGRAMS.contains(&p.as_str()) {
            asks.network_programs.insert(p.clone());
        }
        if INTERPRETERS.contains(&p.as_str()) {
            asks.interpreters.insert(p.clone());
        }
    }
    if !asks.network_programs.is_empty() && !asks.network_declared {
        return Err(format!(
            "says it does not use the network, but runs {} (set network = true and say why)",
            asks.network_programs.iter().cloned().collect::<Vec<_>>().join(", ")
        ));
    }
    if m.look.kind == Kind::Style && !asks.is_empty() {
        return Err("a style look asks for nothing".into());
    }
    let hash = content_hash(dir, &entries)?;
    Ok(Findings {
        entries,
        hash,
        asks,
        notes,
    })
}

/// A derived look's component: one `library` with its components, no
/// `scene`, no logic, no permissions, no service, no `run:`.
pub fn check_component(text: &str, path: &str) -> Result<(), String> {
    let code: String = text
        .lines()
        .map(|l| l.split_once("//").map_or(l, |(c, _)| c))
        .collect::<Vec<_>>()
        .join("\n");
    if code.lines().any(|l| l.trim_start().starts_with("scene ")) {
        return Err(format!("{path}: a component's file is a library, not a scene"));
    }
    if !code.lines().any(|l| l.trim_start().starts_with("library ")) {
        return Err(format!(
            "{path}: a component's file is one `library Name {{ component … }}`"
        ));
    }
    for word in ["permissions", "service", "include"] {
        if find_word(&code, word).is_some() {
            return Err(format!(
                "{path}: a component has no {word} (it is drawn with what its part hands it)"
            ));
        }
    }
    Ok(())
}

/// A face's scene: layout and style only ([`super::face::check_scene`]).
pub fn check_face(text: &str, path: &str) -> Result<(), String> {
    super::face::check_scene(text, path).map(|_| ())
}

/// `dir` itself, made absolute without following its last link.
pub fn absolute(dir: &Path) -> PathBuf {
    if dir.is_absolute() {
        dir.to_owned()
    } else {
        std::env::current_dir()
            .map(|c| c.join(dir))
            .unwrap_or_else(|_| dir.to_owned())
    }
}
