//! What a look's folder holds and what it asks for (victi-session's
//! docs/looks.md, §4): the rules of its kind, the programs its logic runs,
//! its network use, and the hash approvals are kept by.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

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

/// One file of a look.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Relative, with `/`.
    pub path: String,
    pub size: u64,
    pub executable: bool,
}

/// The files of a look's folder, in path order. Refuses links, special
/// files, names that are not plain, and anything past the caps.
pub fn walk(dir: &Path) -> Result<Vec<Entry>, String> {
    let mut out = Vec::new();
    let mut total = 0u64;
    walk_into(dir, "", 0, &mut out, &mut total)?;
    out.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(out)
}

fn walk_into(dir: &Path, rel: &str, depth: usize, out: &mut Vec<Entry>, total: &mut u64) -> Result<(), String> {
    if depth > 16 {
        return Err(format!("{rel}: more than 16 folders deep"));
    }
    let rd = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for ent in rd {
        let ent = ent.map_err(|e| e.to_string())?;
        let name = ent.file_name();
        let name = name
            .to_str()
            .ok_or_else(|| format!("{rel}: a name that is not UTF-8"))?
            .to_owned();
        if name.chars().any(char::is_control) || name.contains('\\') {
            return Err(format!("{rel}{name}: a name with control characters or '\\'"));
        }
        let path = format!("{rel}{name}");
        let meta = fs::symlink_metadata(ent.path()).map_err(|e| format!("{path}: {e}"))?;
        let ft = meta.file_type();
        if ft.is_symlink() {
            return Err(format!("{path}: a symbolic link (a look holds only files and folders)"));
        }
        if ft.is_dir() {
            walk_into(&ent.path(), &format!("{path}/"), depth + 1, out, total)?;
        } else if ft.is_file() {
            if meta.len() > MAX_FILE {
                return Err(format!("{path}: larger than 16 MiB"));
            }
            *total += meta.len();
            if *total > MAX_TOTAL {
                return Err("the look is larger than 64 MiB".into());
            }
            out.push(Entry {
                path,
                size: meta.len(),
                executable: meta.permissions().mode() & 0o111 != 0,
            });
            if out.len() > MAX_ENTRIES {
                return Err("more than 4096 files".into());
            }
        } else {
            return Err(format!("{path}: not a regular file or a folder"));
        }
    }
    Ok(())
}

/// SHA-256 of a file, as lower-case hex.
pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut f = fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut h = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = f.read(&mut buf).map_err(|e| format!("{}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex(&h.finalize()))
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Files that are not the look's content: the package's own manifest and signature.
pub fn is_package_file(path: &str) -> bool {
    path == "files.sha256" || path == "files.sha256.minisig"
}

/// The content hash of a look: SHA-256 over each file's path, executable
/// bit and SHA-256, in path order (the package's own files left out).
pub fn content_hash(dir: &Path, entries: &[Entry]) -> Result<String, String> {
    let mut h = Sha256::new();
    for e in entries.iter().filter(|e| !is_package_file(&e.path)) {
        let fh = sha256_file(&dir.join(&e.path))?;
        h.update(e.path.as_bytes());
        h.update([0, u8::from(e.executable), 0]);
        h.update(fh.as_bytes());
        h.update(b"\n");
    }
    Ok(hex(&h.finalize()))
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
        out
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
        if let Some(p) = &m.face.lock {
            v.push(("face.lock".into(), p));
        }
        if let Some(p) = &m.face.greeter {
            v.push(("face.greeter".into(), p));
        }
        v
    };
    for (what, p) in &named {
        if !has(p) {
            return Err(format!("{what}: \"{p}\" is not in the look"));
        }
    }
    let faces: BTreeSet<&str> = [&m.face.lock, &m.face.greeter]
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
            Kind::Parts | Kind::Shell => {}
        }
    }
    // A face: its folder whole, as the lock and the login screen check it
    // again when they load it (look/face.rs).
    for face in &faces {
        super::face::check(dir, face)?;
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
