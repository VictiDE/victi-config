//! Faces: a look's lock screen and login screen, layout and style only
//! (victi-session's docs/looks.md, "Faces"; docs/writing-a-look.md, §5).
//!
//! A face is a scene the lock (`victi-lock`) or the login screen
//! (`victi-greeter`) shows **under** its own password field. It is given a
//! fixed set of read-only facts and texts (the [contract](LOCK_FACTS)) and
//! asks for one thing: where the field (the lock) or the login card (the
//! login screen) goes ([`REQUEST_LETS`]). It runs no logic, uses no service,
//! reads no file but its own pictures and the shell's `lib/`, gets no key
//! and no pointer. Those rules are checked here, the same way when a look
//! is installed (`victi-look verify`, `install`), when a shell applies it
//! (`check_dir`), and when the lock or the login screen loads it: a face
//! edited in place after it was checked is checked again before it is
//! shown, and refused if it no longer passes.
//!
//! What is checked is the scene's source, word by word (outside comments
//! and texts), so a rule cannot be dodged by spacing or line breaks:
//!
//! * no word that gives a scene something to do beyond drawing: `permissions`,
//!   `service`, `model`, `run`, `spawn`, `launch`, `sys`, `files`, `stream`,
//!   `network`, `say`, `emit`, and the effects on windows and workspaces
//!   (`send`, `workspace`, `quit`, …: [`FORBIDDEN`]);
//! * nothing that takes input or makes a surface: `input`, `keyboard`,
//!   `gesture`, `popup`, `terminal`, `window(s)`, `captures`, a named
//!   `surface`, `on key`, `on submit`;
//! * nothing that reads the pointer away from the scene (`cursor.x`);
//! * imports and includes only of the shell's `../lib/` and the face's own
//!   folder (never `lib:` or `pleamar:` libraries, never `..` beyond `lib/`,
//!   never an absolute path);
//! * pictures only from the face's folder (`image NAME = file "x.png"`) or
//!   from the two texts the program fills with a picture's path
//!   (`user_face`, `wall.file`): no `icon`, no `pixels`, no `figure`, no
//!   `material` (limen's glass shaders run in the compositor);
//! * scene shaders (`shader NAME = file "x.wgsl"`) through a subset: at most
//!   64 KiB, one `fn shade`, no loops, no resources, no other entry point,
//!   no `behind` (scaena's compiler then validates the WGSL itself);
//! * sizes: a scene file at most 256 KiB, a `repeat` at most 1024 turns,
//!   at most 64 files and 16 MiB in the face's folder.
//!
//! What a face cannot be stopped from doing by a check (drawing slowly) is
//! the program's to catch while it runs: the lock and the login screen
//! show their own face underneath, and take the look's away when it is
//! slow or stops.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use super::scan;

/// Which program a face is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Lock,
    Greeter,
}

impl Target {
    pub fn name(self) -> &'static str {
        match self {
            Target::Lock => "lock",
            Target::Greeter => "greeter",
        }
    }
}

/// A face's scene file, at most.
pub const MAX_SCENE: u64 = 256 * 1024;
/// A face's shader, at most (as limen takes its own).
pub const MAX_SHADER: u64 = 64 * 1024;
/// Files in a face's folder, at most.
pub const MAX_FILES: usize = 64;
/// A face's folder, at most.
pub const MAX_TOTAL: u64 = 16 * 1024 * 1024;
/// Turns of one `repeat`, at most.
pub const MAX_REPEAT: i64 = 1024;

/// The facts the lock gives its face, besides the theme's (lib/theme.scn).
/// Each is read-only: the face is told them and can tell nothing back.
pub const LOCK_FACTS: &[&str] = &[
    "ow", // this monitor's width, logical pixels
    "oh", // and height
    "fx", // where the real field is (the lock draws it above the face)
    "fy",
    "fw",
    "fh",
    "phase",            // entry | checking | failed | waiting | unlocked
    "caps",             // Caps Lock is on
    "layouts",          // the keymap has more than one layout
    "user_has_face",    // the user has a picture of their own (user_face)
    "battery.present",  // a battery (not a device's)
    "battery.level",    // 0..100
    "battery.charging", // on the mains and charging
    "wall.kind",        // none | picture | color: the wallpaper the session published
    "wall.r",
    "wall.g",
    "wall.b",
    "wall.contain",
];

/// The texts the lock gives its face.
pub const LOCK_TEXTS: &[&str] = &[
    "clock_text",
    "date_text",
    "user_name",
    "user_initials",
    "user_face",   // a picture's path (only for `image NAME = from user_face`)
    "message",     // "Wrong password", the countdown, "Checking…"
    "layout_name", // the layout in use
    "wall.file",   // the wallpaper's picture (only for `image NAME = from wall.file`)
];

/// The facts the login screen gives its face, besides the theme's.
pub const GREETER_FACTS: &[&str] = &[
    "ow",
    "oh",   // this monitor
    "form", // the login card is on this monitor
    "cx",
    "cy",
    "cw",
    "ch", // where the login card is (the login screen draws it above the face)
    "caps",
    "layouts",
    "busy",   // greetd is thinking
    "failed", // the last answer was wrong
    "wall.kind",
    "wall.r",
    "wall.g",
    "wall.b",
    "wall.contain",
];

/// The texts the login screen gives its face.
pub const GREETER_TEXTS: &[&str] = &[
    "clock_text",
    "date_text",
    "user_name",
    "user_initials",
    "host_name",
    "layout_name",
    "wall.file",
];

/// The `let`s a face may write to ask where the program's own part goes:
/// its centre as a fraction of the monitor's width and height, and (the
/// lock's field only) its size at 11 pt in logical pixels. Each is read as
/// the scene starts (a literal is best); one not written keeps the
/// program's own place.
pub const REQUEST_LETS: [&str; 4] = ["field_x", "field_y", "field_w", "field_h"];

/// The texts a face may read a picture from (`image NAME = from TEXT`).
pub const PICTURE_TEXTS: [&str; 2] = ["user_face", "wall.file"];

/// The contract's facts and texts for a target.
pub fn contract(target: Target) -> (&'static [&'static str], &'static [&'static str]) {
    match target {
        Target::Lock => (LOCK_FACTS, LOCK_TEXTS),
        Target::Greeter => (GREETER_FACTS, GREETER_TEXTS),
    }
}

// ── the words of a scene ──────────────────────────────────────────────

/// A piece of a scene's source: a name or word, a text, or a symbol.
#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Word(String),
    Text(String),
    Number(String),
    Symbol(String),
}

/// The scene's words, without comments; texts kept apart (so a word in a
/// text never counts, and a text is never taken for a word).
pub fn tokens(src: &str) -> Vec<(usize, Token)> {
    let mut out = Vec::new();
    let b: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut line = 1;
    while i < b.len() {
        let c = b[i];
        if c == '\n' {
            line += 1;
            i += 1;
        } else if c.is_whitespace() {
            i += 1;
        } else if c == '/' && b.get(i + 1) == Some(&'/') {
            while i < b.len() && b[i] != '\n' {
                i += 1;
            }
        } else if c == '"' {
            let mut s = String::new();
            i += 1;
            while i < b.len() && b[i] != '"' {
                if b[i] == '\\' && matches!(b.get(i + 1), Some('"') | Some('\\')) {
                    s.push(b[i + 1]);
                    i += 2;
                    continue;
                }
                if b[i] == '\n' {
                    line += 1;
                }
                s.push(b[i]);
                i += 1;
            }
            i += 1;
            out.push((line, Token::Text(s)));
        } else if c.is_alphabetic() || c == '_' || c == '@' {
            let start = i;
            while i < b.len() && (b[i].is_alphanumeric() || matches!(b[i], '_' | '.' | '$' | '@')) {
                // `a..b` is a range, not a name with dots.
                if b[i] == '.' && b.get(i + 1) == Some(&'.') {
                    break;
                }
                i += 1;
            }
            let w: String = b[start..i].iter().collect();
            out.push((line, Token::Word(w.trim_end_matches('.').to_owned())));
        } else if c.is_ascii_digit() {
            let start = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == '.' || b[i] == '%') {
                if b[i] == '.' && b.get(i + 1) == Some(&'.') {
                    break;
                }
                i += 1;
            }
            out.push((line, Token::Number(b[start..i].iter().collect())));
        } else if c == '#' {
            let start = i;
            i += 1;
            while i < b.len() && b[i].is_ascii_hexdigit() {
                i += 1;
            }
            out.push((line, Token::Number(b[start..i].iter().collect())));
        } else {
            let two: String = b[i..(i + 2).min(b.len())].iter().collect();
            if ["..", "->", "<=", ">=", "==", "!="].contains(&two.as_str()) {
                out.push((line, Token::Symbol(two)));
                i += 2;
            } else {
                out.push((line, Token::Symbol(c.to_string())));
                i += 1;
            }
        }
    }
    out
}

/// Words a face may not use (their first part, before a dot), and why.
/// They are the language's words for logic, services, input, other
/// surfaces and the effects that act on the session; a face cannot use them
/// as names of its own either.
const FORBIDDEN: &[(&str, &str)] = &[
    (
        "permissions",
        "a permissions block (a face has no logic to give them to)",
    ),
    ("service", "a service (a face is told what it shows)"),
    ("services", "services"),
    ("model", "a model (a list a face's logic would fill)"),
    ("run", "a program"),
    ("spawn", "a program"),
    ("launch", "launching a program"),
    ("sys", "the system's services"),
    ("files", "files"),
    ("stream", "a stream"),
    ("network", "the network"),
    ("say", "telling another scene"),
    ("emit", "telling the program anything"),
    ("input", "a text field (the field is the program's own)"),
    ("keyboard", "the keyboard (keys go to the program alone)"),
    ("gesture", "gestures (a face takes no input)"),
    ("posture", "gestures (a face takes no input)"),
    ("popup", "a popup"),
    ("terminal", "a terminal"),
    ("windows", "other programs' windows"),
    ("window", "other programs' windows"),
    ("captures", "capturing the screen"),
    ("send", "acting on windows"),
    ("swap", "acting on windows"),
    ("workspace", "acting on workspaces"),
    ("dock", "acting on windows"),
    ("accept", "acting on windows"),
    ("promote", "acting on windows"),
    ("fullscreen", "acting on windows"),
    ("minimize", "acting on windows"),
    ("maximize", "acting on windows"),
    ("restore", "acting on windows"),
    ("float", "acting on windows"),
    ("tile", "acting on windows"),
    ("quit", "quitting"),
    ("figure", "an SVG figure (a face draws PNG, JPEG or WebP pictures)"),
    ("material", "a material (glass shaders run in the compositor)"),
];

fn word(t: &Token) -> Option<&str> {
    match t {
        Token::Word(w) => Some(w),
        _ => None,
    }
}

fn text(t: &Token) -> Option<&str> {
    match t {
        Token::Text(s) => Some(s),
        _ => None,
    }
}

/// A path a face names (an import, an include, a picture, a shader):
/// relative, inside its own folder, or the shell's `lib/` when `lib` is
/// allowed. Returns the path inside the face's folder (`None` for `lib/`).
fn inner_path(p: &str, lib: bool) -> Result<Option<String>, String> {
    if p.contains(':') {
        return Err(format!(
            "\"{p}\": a library by name (a face imports the shell's lib/ and its own files only)"
        ));
    }
    if p.starts_with('/') || p.contains('\\') || p.contains('\0') {
        return Err(format!("\"{p}\": an absolute path (a face reads its own files only)"));
    }
    if lib && let Some(rest) = p.strip_prefix("../lib/") {
        if super::manifest::valid_inner_path(rest) {
            return Ok(None);
        }
        return Err(format!("\"{p}\": only files of the shell's lib/ itself"));
    }
    if !super::manifest::valid_inner_path(p) {
        return Err(format!("\"{p}\": outside the face's folder"));
    }
    Ok(Some(p.to_owned()))
}

/// What a face's scene names of its folder: pictures, shaders, its parts.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Named {
    pub pictures: BTreeSet<String>,
    pub shaders: BTreeSet<String>,
    pub scenes: BTreeSet<String>,
}

/// Checks a face's scene (or a part it includes, or a library it imports):
/// layout and style only. `path` is said in the errors. What it names of
/// its folder is returned, to be checked in turn.
pub fn check_scene(src: &str, path: &str) -> Result<Named, String> {
    if src.len() as u64 > MAX_SCENE {
        return Err(format!("{path}: larger than 256 KiB"));
    }
    let toks = tokens(src);
    let mut named = Named::default();
    let err = |line: usize, what: String| Err(format!("{path}:{line}: {what}"));
    for (k, (line, t)) in toks.iter().enumerate() {
        let next = |n: usize| toks.get(k + n).map(|x| &x.1);
        let Some(w) = word(t) else { continue };
        let first = w.split('.').next().unwrap_or(w);
        if let Some((_, why)) = FORBIDDEN.iter().find(|(f, _)| *f == first) {
            return err(*line, format!("a face holds layout and style only, not {why}"));
        }
        if w == "cursor.x" || w == "cursor.y" || w.ends_with(".cursor.x") || w.ends_with(".cursor.y") {
            return err(*line, "a face does not follow the pointer".into());
        }
        match w {
            "on" => {
                if let Some(Token::Word(trigger)) = next(1)
                    && matches!(trigger.as_str(), "key" | "submit")
                {
                    return err(
                        *line,
                        format!("`on {trigger}`: keys go to the program alone, never to a face"),
                    );
                }
            }
            "font" => {
                if next(1).and_then(word) == Some("file") || next(2).and_then(word) == Some("file") {
                    return err(*line, "a font of its own (a face uses the shell's fonts)".into());
                }
            }
            "surface" => {
                if next(1) != Some(&Token::Symbol("{".into())) {
                    return err(*line, "a named surface (a face is drawn on the program's own)".into());
                }
            }
            "import" | "include" => {
                let Some(p) = next(1).and_then(text) else {
                    return err(*line, format!("`{w}` without a path"));
                };
                match inner_path(p, true) {
                    Ok(Some(own)) => {
                        named.scenes.insert(own);
                    }
                    Ok(None) => {}
                    Err(e) => return err(*line, format!("{w} {e}")),
                }
            }
            "image" => {
                // `image NAME = KIND …`; `image NAME { … }` draws one.
                if next(2) == Some(&Token::Symbol("=".into())) {
                    match next(3).and_then(word) {
                        Some("file") => {
                            let Some(p) = next(4).and_then(text) else {
                                return err(*line, "`image … = file` without a path".into());
                            };
                            match inner_path(p, false) {
                                Ok(Some(own)) => {
                                    named.pictures.insert(own);
                                }
                                Ok(None) => unreachable!(),
                                Err(e) => return err(*line, format!("image {e}")),
                            }
                        }
                        Some("from") => {
                            let from = next(4).and_then(word).unwrap_or("");
                            if !PICTURE_TEXTS.contains(&from) {
                                return err(
                                    *line,
                                    format!(
                                        "`image … = from {from}`: a face shows a picture of its own folder, the user's (user_face) or the wallpaper (wall.file)"
                                    ),
                                );
                            }
                        }
                        Some(kind) => {
                            return err(
                                *line,
                                format!("`image … = {kind}`: a face shows pictures of its own folder only"),
                            );
                        }
                        None => return err(*line, "`image … =` without a kind".into()),
                    }
                }
            }
            "shader" => {
                if next(2) == Some(&Token::Symbol("=".into())) {
                    if next(3).and_then(word) != Some("file") {
                        return err(*line, "a shader comes from a file of the face's".into());
                    }
                    let Some(p) = next(4).and_then(text) else {
                        return err(*line, "`shader … = file` without a path".into());
                    };
                    match inner_path(p, false) {
                        Ok(Some(own)) if own.ends_with(".wgsl") => {
                            named.shaders.insert(own);
                        }
                        Ok(_) => return err(*line, format!("shader \"{p}\": not a .wgsl file")),
                        Err(e) => return err(*line, format!("shader {e}")),
                    }
                }
            }
            "repeat" => {
                // repeat NAME in A .. B
                let (a, b) = (next(3), next(5));
                if next(4) == Some(&Token::Symbol("..".into())) {
                    let n = |t: Option<&Token>| match t {
                        Some(Token::Number(n)) => n.parse::<i64>().ok(),
                        _ => None,
                    };
                    if let (Some(a), Some(b)) = (n(a), n(b))
                        && (b - a).abs() > MAX_REPEAT
                    {
                        return err(
                            *line,
                            format!("a repeat of {} turns (at most {MAX_REPEAT})", (b - a).abs()),
                        );
                    }
                }
            }
            _ => {}
        }
    }
    Ok(named)
}

/// Checks a face's scene shader: the subset a face may use.
pub fn check_shader(src: &str, path: &str) -> Result<(), String> {
    if src.len() as u64 > MAX_SHADER {
        return Err(format!("{path}: a shader larger than 64 KiB"));
    }
    let toks = tokens(src);
    let words: Vec<&str> = toks.iter().filter_map(|(_, t)| word(t)).collect();
    for (w, why) in [
        ("loop", "a loop"),
        ("for", "a loop"),
        ("while", "a loop"),
        ("@group", "a resource"),
        ("@binding", "a resource"),
        ("@vertex", "another entry point"),
        ("@fragment", "another entry point"),
        ("@compute", "another entry point"),
        ("storage", "a storage buffer"),
        ("uniform", "a uniform buffer"),
        ("workgroup", "workgroup memory"),
        ("override", "an override"),
        ("behind", "a capture of what is behind"),
        ("behind_frosted", "a capture of what is behind"),
    ] {
        if words.contains(&w) {
            return Err(format!(
                "{path}: a face's shader has no {why} (a face's shaders are one `fn shade` without loops)"
            ));
        }
    }
    let shades = toks
        .windows(2)
        .filter(|p| word(&p[0].1) == Some("fn") && word(&p[1].1) == Some("shade"))
        .count();
    if shades != 1 {
        return Err(format!(
            "{path}: a face's shader has one `fn shade(s: Shader) -> vec4<f32>`"
        ));
    }
    Ok(())
}

/// The files of a face's folder, checked.
#[derive(Debug, Clone)]
pub struct Checked {
    /// The face's folder inside the look (`face/`), or empty for the look's root.
    pub folder: String,
    /// The face's scene, inside its folder (`lock.scn`).
    pub scene: String,
    /// The files to copy, inside the folder: scenes, pictures, shaders.
    pub files: Vec<String>,
    /// The hash of those files ([`hash`]).
    pub hash: String,
}

fn ext(p: &str) -> String {
    p.rsplit('/')
        .next()
        .and_then(|n| n.rsplit_once('.'))
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default()
}

/// Checks a face of the look in `look_dir`: `face` is its scene's path in
/// the look (`face/lock.scn`). Its folder holds only scenes (each checked
/// as [`check_scene`]), pictures (PNG, JPEG, WebP, by their first bytes),
/// shaders ([`check_shader`]) and plain text; the scene and everything it
/// names is in that folder.
pub fn check(look_dir: &Path, face: &str) -> Result<Checked, String> {
    if !super::manifest::valid_inner_path(face) || !(face.ends_with(".scn") || face.ends_with(".plm")) {
        return Err(format!("{face}: not a scene inside the look"));
    }
    let (folder, scene) = match face.rsplit_once('/') {
        Some((d, f)) => (d.to_owned(), f.to_owned()),
        None => {
            return Err(format!(
                "{face}: a face is in a folder of its own (face/lock.scn), beside which the shell's lib/ is found"
            ));
        }
    };
    let root = look_dir.join(&folder);
    let entries = scan::walk(&root).map_err(|e| format!("{folder}/: {e}"))?;
    if entries.len() > MAX_FILES {
        return Err(format!("{folder}/: more than {MAX_FILES} files"));
    }
    let total: u64 = entries.iter().map(|e| e.size).sum();
    if total > MAX_TOTAL {
        return Err(format!("{folder}/: larger than 16 MiB"));
    }
    let mut files = Vec::new();
    let mut named = Named::default();
    named.scenes.insert(scene.clone());
    let mut scenes = Vec::new();
    for e in &entries {
        let rel = format!("{folder}/{}", e.path);
        if e.executable {
            return Err(format!("{rel}: an executable file"));
        }
        let kind = scan::file_kind(&root, e)?;
        match kind {
            scan::FileKind::Scene => {
                let src = fs::read_to_string(root.join(&e.path)).map_err(|err| format!("{rel}: {err}"))?;
                let n = check_scene(&src, &rel)?;
                named.pictures.extend(n.pictures);
                named.shaders.extend(n.shaders);
                named.scenes.extend(n.scenes);
                scenes.push(e.path.clone());
                files.push(e.path.clone());
            }
            scan::FileKind::Picture if ext(&e.path) != "svg" => files.push(e.path.clone()),
            scan::FileKind::Shader => {
                let src = fs::read_to_string(root.join(&e.path)).map_err(|err| format!("{rel}: {err}"))?;
                check_shader(&src, &rel)?;
                files.push(e.path.clone());
            }
            scan::FileKind::Text => {}
            scan::FileKind::Logic => return Err(format!("{rel}: a face has no logic")),
            _ => {
                return Err(format!(
                    "{rel}: a file a face may not carry (scenes, PNG/JPEG/WebP pictures, shaders)"
                ));
            }
        }
    }
    let has = |p: &str| entries.iter().any(|e| e.path == p);
    if !has(&scene) {
        return Err(format!("{face}: not in the look"));
    }
    for (what, set) in [
        ("picture", &named.pictures),
        ("shader", &named.shaders),
        ("scene", &named.scenes),
    ] {
        for p in set.iter() {
            if !has(p) {
                return Err(format!("{face}: the {what} \"{p}\" is not in {folder}/"));
            }
        }
    }
    for p in &named.pictures {
        if !matches!(ext(p).as_str(), "png" | "jpg" | "jpeg" | "webp") {
            return Err(format!("{face}: \"{p}\" is not a PNG, JPEG or WebP picture"));
        }
    }
    let hash = hash(&root, &files)?;
    Ok(Checked {
        folder,
        scene,
        files,
        hash,
    })
}

/// SHA-256 over each file's path and SHA-256, in order.
pub fn hash(root: &Path, files: &[String]) -> Result<String, String> {
    let mut h = Sha256::new();
    let mut sorted: Vec<&String> = files.iter().collect();
    sorted.sort();
    for f in sorted {
        h.update(f.as_bytes());
        h.update([0]);
        h.update(scan::sha256_file(&root.join(f))?.as_bytes());
        h.update(b"\n");
    }
    Ok(scan::hex(&h.finalize()))
}

/// A face made ready to show: its files and the shell's `lib/` (restyled)
/// copied into a folder of the program's own.
#[derive(Debug, Clone)]
pub struct Prepared {
    /// The face's scene in the copy (`DEST/face/lock.scn`).
    pub scene: PathBuf,
    /// The copy's folder of the face's files (`DEST/face`).
    pub folder: PathBuf,
    /// The hash of the face's files as checked (and as copied).
    pub hash: String,
}

/// Copies a checked face and the shell's `lib/` (from `shell_root`, the
/// folder of the shell's scenes), restyled by `style`, into `dest`:
/// `dest/lib/` and `dest/face/`, so the face's `../lib/` is the shell's.
/// The copy is checked against the hash the face was checked with: a file
/// that changed in between is refused.
pub fn prepare(
    look_dir: &Path,
    checked: &Checked,
    shell_root: &Path,
    style: &super::manifest::Style,
    dest: &Path,
) -> Result<Prepared, String> {
    let _ = fs::remove_dir_all(dest);
    copy_tree(&shell_root.join("lib"), &dest.join("lib")).map_err(|e| format!("the shell's lib/: {e}"))?;
    super::style::apply_to_tree(dest, style)?;
    let folder = dest.join("face");
    let src = look_dir.join(&checked.folder);
    for f in &checked.files {
        let to = folder.join(f);
        if let Some(p) = to.parent() {
            fs::create_dir_all(p).map_err(|e| format!("{}: {e}", p.display()))?;
        }
        fs::copy(src.join(f), &to).map_err(|e| format!("{}/{f}: {e}", checked.folder))?;
    }
    let copied = hash(&folder, &checked.files)?;
    if copied != checked.hash {
        return Err(format!(
            "{}: changed while it was being copied; it is checked again",
            checked.folder
        ));
    }
    Ok(Prepared {
        scene: folder.join(&checked.scene),
        folder,
        hash: copied,
    })
}

/// A folder's files and folders (no links), copied.
fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_tree(&entry.path(), &to.join(entry.file_name()))?;
        } else if kind.is_file() {
            fs::copy(entry.path(), to.join(entry.file_name()))?;
        }
    }
    Ok(())
}

/// Where a face asks for the program's part, clamped to what the program
/// allows: the centre as fractions of the monitor (0.1 to 0.9), and for
/// the lock's field its size at 11 pt (200 to 640 by 36 to 72 logical
/// pixels). `None` for what the face does not say.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Request {
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub w: Option<f64>,
    pub h: Option<f64>,
}

impl Request {
    /// From the `let`s the scene says ([`REQUEST_LETS`], in that order).
    pub fn from_lets(values: [Option<f32>; 4]) -> Request {
        let ok = |v: Option<f32>| v.map(f64::from).filter(|v| v.is_finite());
        Request {
            x: ok(values[0]).map(|v| v.clamp(0.1, 0.9)),
            y: ok(values[1]).map(|v| v.clamp(0.1, 0.9)),
            w: ok(values[2]).map(|v| v.clamp(200.0, 640.0)),
            h: ok(values[3]).map(|v| v.clamp(36.0, 72.0)),
        }
    }

    /// A rectangle of `size` (at 11 pt, scaled by `font_size`) on a monitor
    /// of `monitor`, centred where asked (else at `default` fractions),
    /// kept 16 px inside the monitor's edges: `(x, y, w, h)`.
    pub fn place(
        &self,
        monitor: (u32, u32),
        size: (f64, f64),
        font_size: f64,
        default: (f64, f64),
    ) -> (i32, i32, u32, u32) {
        let f = (font_size / 11.0).clamp(0.75, 3.0);
        let (mw, mh) = (f64::from(monitor.0), f64::from(monitor.1));
        let w = (self.w.unwrap_or(size.0) * f).min(mw - 32.0).max(1.0).round();
        let h = (self.h.unwrap_or(size.1) * f).min(mh - 32.0).max(1.0).round();
        let cx = self.x.unwrap_or(default.0) * mw;
        let cy = self.y.unwrap_or(default.1) * mh;
        // 16 px inside the monitor where there is room (and never a lower
        // bound above the upper one, however small the monitor).
        let hold = |v: f64, room: f64| {
            let hi = (room - 16.0).max(0.0);
            v.clamp(16.0_f64.min(hi), hi).round()
        };
        let x = hold(cx - w / 2.0, mw - w);
        let y = hold(cy - h / 2.0, mh - h);
        (x as i32, y as i32, w as u32, h as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(src: &str) {
        if let Err(e) = check_scene(src, "f.scn") {
            panic!("refused: {e}\n{src}");
        }
    }

    fn refused(src: &str, part: &str) {
        match check_scene(src, "f.scn") {
            Ok(_) => panic!("taken: {src}"),
            Err(e) => assert!(e.contains(part), "{e:?} does not say {part:?}"),
        }
    }

    const PLAIN: &str = "language 0.9\nimport \"../lib/tokens.scn\"\nscene Face {\n    surface { size: full, full }\n    include \"../lib/theme.scn\"\n    fact ow = 0\n    text clock_text = \"--:--\"\n    image me = from user_face, 0, 0\n    image bg = file \"back.png\", 0, 0\n    let field_y = 0.7\n    repeat k in 0..4 { box { from: k, 0; size: 1, 1 } }\n    text clock_text { at: ow / 2, 100; size: 40; color: #fff } // the clock: service run input\n    text \"no input, no run\" { at: 1, 1 }\n}\n";

    #[test]
    fn a_plain_face_is_taken() {
        ok(PLAIN);
        let n = check_scene(PLAIN, "f.scn").unwrap();
        assert!(n.pictures.contains("back.png"));
    }

    #[test]
    fn every_forbidden_construct_is_refused() {
        refused("scene F { permissions { services: \"clock\" } }", "permissions");
        refused("scene F { service clock as c { time: text } }", "service");
        refused("scene F {\n service\n clock as c { time: text } }", "service");
        refused("scene F { input name { at: 0, 0 } }", "text field");
        refused("scene F { popup menu { box { } } }", "popup");
        refused("scene F { terminal t { } }", "terminal");
        refused("scene F { windows w { } }", "windows");
        refused("scene F { surface { keyboard: exclusive } }", "keyboard");
        refused("scene F { surface other { size: 1, 1 } }", "named surface");
        refused("scene F { on key Escape { x: 1 } }", "keys go to the program");
        refused("scene F { on submit pw { x: 1 } }", "on submit");
        refused("scene F { let gx = cursor.x }", "pointer");
        refused("scene F { let gx = nook.cursor.y }", "pointer");
        refused("import \"lib:tide/tokens\"\nscene F {}", "library by name");
        refused("import \"pleamar:ui\"\nscene F {}", "library by name");
        refused("import \"/usr/share/x.scn\"\nscene F {}", "absolute");
        refused("import \"../../x.scn\"\nscene F {}", "outside");
        refused("import \"../lib/../x.scn\"\nscene F {}", "lib/ itself");
        refused("scene F { include \"../other/x.scn\" }", "outside");
        refused("scene F { image a = icon \"firefox\", 1, 1 }", "own folder only");
        refused("scene F { image a = pixels \"p\", 1, 1 }", "own folder only");
        refused("scene F { image a = file \"/etc/x.png\", 1, 1 }", "absolute");
        refused("scene F { image a = file \"../x.png\", 1, 1 }", "outside");
        refused("scene F { text p = \"/x.png\"\n image a = from p, 1, 1 }", "from p");
        refused("scene F { figure hat = file \"hat.svg\" }", "figure");
        refused(
            "scene F { font mine file \"/usr/share/fonts/x.ttf\" }",
            "font of its own",
        );
        refused("scene F { material m = file \"m.wgsl\" { } }", "material");
        refused("scene F { shader s = file \"../s.wgsl\" }", "outside");
        refused("scene F { shader s = file \"s.txt\" }", "not a .wgsl");
        refused("scene F { repeat i in 0..100000 { box { } } }", "100000 turns");
        refused("scene F { let s = stream }", "stream");
        refused("scene F { let f = files.read }", "files");
        refused("scene F { let a = sys.ask }", "system's services");
        refused("scene F { let n = network.up }", "network");
        refused("scene F { let x = run }", "program");
        refused("scene F { let x = spawn }", "program");
        refused("scene F { on idle 5 { launch \"foot\" } }", "launching");
        refused("scene F { on change phase { emit unlock } }", "telling the program");
        refused("scene F { on change phase { send win(0) aside } }", "acting on windows");
        refused("scene F { on change phase { workspace 2 } }", "workspaces");
        refused("scene F { on change phase { quit } }", "quitting");
        refused("scene F { window w { at: 0, 0 } }", "windows");
        refused("scene F { surface { captures: true } }", "capturing");
        refused("scene F { model rows: list }", "model");
        refused("scene F { gesture swipe { } }", "gestures");
        let big = format!("scene F {{ {} }}", "box { }\n".repeat(40_000));
        refused(&big, "256 KiB");
    }

    #[test]
    fn shaders_are_one_shade_without_loops() {
        let good = "fn shade(s: Shader) -> vec4<f32> { return vec4<f32>(s.uv, 0.0, 1.0); }";
        assert!(check_shader(good, "s.wgsl").is_ok());
        for (bad, why) in [
            ("fn shade(s: Shader) -> vec4<f32> { loop { } }", "loop"),
            (
                "fn shade(s: Shader) -> vec4<f32> { for (var i = 0; i < 9; i++) { } }",
                "loop",
            ),
            ("fn shade(s: Shader) -> vec4<f32> { while (true) { } }", "loop"),
            (
                "@group(0) @binding(0) var<uniform> u: f32;\nfn shade(s: Shader) -> vec4<f32> {}",
                "resource",
            ),
            (
                "@fragment fn main() {}\nfn shade(s: Shader) -> vec4<f32> {}",
                "entry point",
            ),
            ("fn other() {}", "one `fn shade"),
            (
                "fn shade(s: Shader) -> vec4<f32> { return behind(s, s.pos); }",
                "capture",
            ),
        ] {
            let e = check_shader(bad, "s.wgsl").unwrap_err();
            assert!(e.contains(why), "{e}");
        }
        assert!(
            check_shader(&"// x\n".repeat(20_000), "s.wgsl")
                .unwrap_err()
                .contains("64 KiB")
        );
    }

    fn write(dir: &Path, rel: &str, bytes: &[u8]) {
        let p = dir.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, bytes).unwrap();
    }

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";

    #[test]
    fn a_faces_folder_is_checked_whole_and_hashed() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path();
        write(d, "face/lock.scn", PLAIN.as_bytes());
        write(d, "face/back.png", PNG);
        write(d, "face/README.md", b"a face\n");
        let c = check(d, "face/lock.scn").unwrap();
        assert_eq!(c.folder, "face");
        assert_eq!(c.files, vec!["back.png".to_owned(), "lock.scn".to_owned()]);
        // The same files, the same hash; one changed, another.
        assert_eq!(check(d, "face/lock.scn").unwrap().hash, c.hash);
        write(d, "face/back.png", b"\x89PNG\r\n\x1a\n\0\0\0\rIHDX");
        assert_ne!(check(d, "face/lock.scn").unwrap().hash, c.hash);
        // A picture it names that is not there; logic; a scene in a part.
        fs::remove_file(d.join("face/back.png")).unwrap();
        assert!(check(d, "face/lock.scn").unwrap_err().contains("back.png"));
        write(d, "face/back.png", PNG);
        write(d, "face/lock.luau", b"print(1)\n");
        assert!(check(d, "face/lock.scn").unwrap_err().contains("no logic"));
        fs::remove_file(d.join("face/lock.luau")).unwrap();
        write(d, "face/part.scn", b"part P { service x as y { } }\n");
        assert!(check(d, "face/lock.scn").unwrap_err().contains("service"));
        fs::remove_file(d.join("face/part.scn")).unwrap();
        write(d, "face/x.so", b"\x7fELF");
        assert!(check(d, "face/lock.scn").unwrap_err().contains("may not carry"));
        fs::remove_file(d.join("face/x.so")).unwrap();
        write(d, "face/fake.png", b"not a picture");
        assert!(check(d, "face/lock.scn").is_err());
        fs::remove_file(d.join("face/fake.png")).unwrap();
        // At the look's root: no lib/ beside it.
        write(d, "lock.scn", PLAIN.as_bytes());
        assert!(check(d, "lock.scn").unwrap_err().contains("folder of its own"));
        assert!(check(d, "face/lock.scn").is_ok());
    }

    #[test]
    fn a_prepared_face_has_the_shells_lib_beside_it() {
        let t = tempfile::tempdir().unwrap();
        let look = t.path().join("look");
        write(&look, "face/lock.scn", PLAIN.as_bytes());
        write(&look, "face/back.png", PNG);
        let shell = t.path().join("shell");
        write(&shell, "lib/tokens.scn", b"library T {\n    let radius_island = 9\n}\n");
        write(&shell, "lib/theme.scn", b"part Theme { }\n");
        let c = check(&look, "face/lock.scn").unwrap();
        let mut style = super::super::manifest::Style::default();
        style.tokens.insert("radius_island".into(), toml::Value::Integer(4));
        let dest = t.path().join("dest");
        let p = prepare(&look, &c, &shell, &style, &dest).unwrap();
        assert_eq!(p.scene, dest.join("face/lock.scn"));
        assert!(
            fs::read_to_string(dest.join("lib/tokens.scn"))
                .unwrap()
                .contains("let radius_island = 4")
        );
        assert!(dest.join("face/back.png").is_file());
        assert_eq!(p.hash, c.hash);
    }

    #[test]
    fn a_request_is_held_on_the_monitor() {
        let none = Request::default();
        assert_eq!(
            none.place((1280, 720), (312.0, 44.0), 11.0, (0.5, 0.6)),
            (484, 410, 312, 44)
        );
        let r = Request::from_lets([Some(0.0), Some(2.0), Some(5000.0), Some(1.0)]);
        assert_eq!(r.x, Some(0.1));
        assert_eq!(r.y, Some(0.9));
        assert_eq!(r.w, Some(640.0));
        assert_eq!(r.h, Some(36.0));
        let (x, y, w, h) = r.place((1280, 720), (312.0, 44.0), 11.0, (0.5, 0.6));
        assert!(
            x >= 16 && y >= 16 && x as u32 + w <= 1264 && y as u32 + h <= 704,
            "{x} {y} {w} {h}"
        );
        // A small monitor: the field fits.
        let (x, y, w, h) = r.place((300, 200), (312.0, 44.0), 22.0, (0.5, 0.6));
        assert!(x >= 0 && y >= 0 && x as u32 + w <= 300 && y as u32 + h <= 200);
        // Monitors far too small for it: placed, never a panic.
        for m in [(1, 1), (10, 10), (40, 30)] {
            let (x, y, _, _) = r.place(m, (312.0, 44.0), 11.0, (0.5, 0.6));
            assert!(x >= 0 && y >= 0, "{m:?}");
        }
    }
}
