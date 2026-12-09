//! Faces: a look's lock screen and login screen, everything around the
//! password field (victi-session's docs/looks.md, "Faces";
//! docs/writing-a-look.md, §5).
//!
//! A face is a scene the lock (`victi-lock`) or the login screen
//! (`victi-greeter`) shows **under** its own zone: the password field, what
//! happened, Caps Lock and the layout, the buttons. The program draws that
//! zone last, on its own opaque plate, at one of a fixed set of places
//! ([`Anchor`]) the look chooses in `[lock]` / `[greeter]`, of one of three
//! widths ([`ZoneSize`]); the face is told where it is and cannot draw
//! there. A face is given a fixed set of read-only facts and texts (the
//! [contract](LOCK_FACTS)), runs no logic, uses no service, reads no file
//! but its own pictures and the shell's `lib/`, gets no key and no pointer:
//! it is drawn by a process of its own with no connection to the
//! compositor, the session or the network (victi-shell's
//! lock/src/facework.rs). Those rules are checked here, the same way when a
//! look is installed (`victi-look verify`, `install`), when a shell applies
//! it (`check_dir`), and when the lock or the login screen loads it: a face
//! edited in place after it was checked is checked again before it is
//! shown, and refused if it no longer passes.
//!
//! What is checked is the scene's source, word by word (outside comments),
//! so a rule cannot be dodged by spacing or line breaks:
//!
//! * no word that gives a scene something to do beyond drawing: `permissions`,
//!   `service`, `model`, `run`, `spawn`, `launch`, `sys`, `files`, `stream`,
//!   `network`, `say`, `emit`, `play`, and the effects on windows and
//!   workspaces (`send`, `workspace`, `quit`, …: [`FORBIDDEN`]);
//! * nothing that takes input, can be focused or pressed, or makes a
//!   surface: `input`, `keyboard`, `gesture`, `popup`, `terminal`,
//!   `window(s)`, `captures`, `zone`, `hints`, `focus`, a named `surface`,
//!   any trigger but `on change` and `on still`, the pointer's and the
//!   keyboard's values (`cursor`, `pointer`, `wheel`, `scroll`, `key`, …),
//!   and the properties of zones, fields and assistive technology
//!   (`active:`, `label:`, `role:`, `placeholder:`, `secret:`, …);
//! * no text that pretends to be the lock's zone: a row of three or more
//!   mask characters (`•••`, `***`), or the words of a login ("password",
//!   "unlock", "log in", …: [`spoofs`]);
//! * imports and includes only of the shell's `../lib/` and the face's own
//!   folder (never `lib:` or `pleamar:` libraries, never `..` beyond `lib/`,
//!   never an absolute path);
//! * pictures only from the face's folder (`image NAME = file "x.png"`) or
//!   from the two texts the program fills with a picture's path
//!   (`user_face`, `wall.file`): no `icon`, no `pixels`, no `figure`, no
//!   `material` (limen's glass shaders run in the compositor);
//! * scene shaders (`shader NAME = file "x.wgsl"`) through a subset: at most
//!   64 KiB, one `fn shade`, no loops, no resources, no other entry point,
//!   no `behind`, not the pointer (scaena's compiler then validates the
//!   WGSL itself);
//! * a face that moves by itself (`time`, `every`, `blink`, `wave`, `spin`,
//!   particles, an animated picture, a shader reading the time) says so:
//!   `motion = "continuous"` ([`check_declared`]);
//! * sizes: a scene file at most 256 KiB, a `repeat` at most 1024 turns,
//!   at most 64 files and 16 MiB in the face's folder.
//!
//! What a face cannot be stopped from doing by a check (drawing slowly,
//! eating memory) is the program's to catch while it runs: the lock and the
//! login screen show their own face until the look's has drawn, and take
//! it away when it is slow, too big or stops ([`check_owned`] is the login
//! screen's further rule: the system's looks only, as root installed them).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use super::manifest::{Anchor, FaceMotion, ScreenFace, ZoneSize};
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

/// The facts the lock gives its face, besides the theme's (lib/theme.scn:
/// the scheme, the accent, the colour roles, the font, high contrast,
/// reduced motion). Each is read-only: the face is told them and can tell
/// nothing back. Nothing about what is typed (not even how much), the
/// failures, Caps Lock or the session is ever among them.
pub const LOCK_FACTS: &[&str] = &[
    "ow",     // this monitor's width, logical pixels
    "oh",     // and height
    "zone.x", // where the lock's own zone is (the field, its messages):
    "zone.y", // the lock draws it last, on its own opaque plate, and
    "zone.w", // nothing of the face shows there
    "zone.h",
    "layouts",          // the keymap has more than one layout
    "user_has_face",    // the user has a picture of their own (user_face)
    "battery.present",  // a battery (not a device's)
    "battery.level",    // 0..100
    "battery.charging", // on the mains and charging
    "media.playing",    // something plays (an MPRIS player says Playing)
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
    "layout_name", // the layout in use
    "media.title", // what plays: only if the person allowed it ([lock] media_title), else empty
    "wall.file",   // the wallpaper's picture (only for `image NAME = from wall.file`)
];

/// The facts the login screen gives its face, besides the theme's. Nothing
/// about who is picked, what is typed, the answers or the failures.
pub const GREETER_FACTS: &[&str] = &[
    "ow",
    "oh",   // this monitor
    "form", // the login card is on this monitor
    "zone.x",
    "zone.y",
    "zone.w",
    "zone.h", // where the login card is (the login screen draws it last, opaque)
    "layouts",
    "battery.present",
    "battery.level",
    "battery.charging",
    "wall.kind",
    "wall.r",
    "wall.g",
    "wall.b",
    "wall.contain",
];

/// The texts the login screen gives its face.
pub const GREETER_TEXTS: &[&str] = &["clock_text", "date_text", "host_name", "layout_name", "wall.file"];

/// The texts a face may read a picture from (`image NAME = from TEXT`).
pub const PICTURE_TEXTS: [&str; 2] = ["user_face", "wall.file"];

/// The contract's facts and texts for a target.
pub fn contract(target: Target) -> (&'static [&'static str], &'static [&'static str]) {
    match target {
        Target::Lock => (LOCK_FACTS, LOCK_TEXTS),
        Target::Greeter => (GREETER_FACTS, GREETER_TEXTS),
    }
}

// ── the zone ─────────────────────────────────────────────────────────

/// The lock's zone at the default text size (11 pt): its widths for
/// `small`, `medium` and `large`, and its one height (16 px round a 40 px
/// field, a line for what happened, a line for Caps Lock or the hints).
pub const ZONE_WIDTHS: [f64; 3] = [300.0, 360.0, 440.0];
pub const ZONE_HEIGHT: f64 = 132.0;

/// The lock's zone in logical pixels for a size and the person's font size.
pub fn zone_size(size: ZoneSize, font_size: f64) -> (f64, f64) {
    let f = (font_size / 11.0).clamp(0.75, 3.0);
    let w = match size {
        ZoneSize::Small => ZONE_WIDTHS[0],
        ZoneSize::Medium => ZONE_WIDTHS[1],
        ZoneSize::Large => ZONE_WIDTHS[2],
    };
    ((w * f).round(), (ZONE_HEIGHT * f).round())
}

/// Where a zone (or the login screen's card) of `zone` logical pixels goes
/// on a monitor of `monitor` for an anchor: `(x, y, w, h)`, inside the
/// monitor (a margin of 4 % of its smaller side, at least 24 px, where
/// there is room), never larger than it.
pub fn place(anchor: Anchor, monitor: (u32, u32), zone: (f64, f64)) -> (i32, i32, u32, u32) {
    let (mw, mh) = (f64::from(monitor.0.max(1)), f64::from(monitor.1.max(1)));
    let m = (mw.min(mh) * 0.04).round().max(24.0);
    let w = zone.0.min(mw - 2.0 * m).max(1.0).min(mw).round();
    let h = zone.1.min(mh - 2.0 * m).max(1.0).min(mh).round();
    let (x, y) = match anchor {
        Anchor::Center => (mw / 2.0 - w / 2.0, mh * 0.62 - h / 2.0),
        Anchor::LeftThird => (mw / 6.0 - w / 2.0, mh * 0.6 - h / 2.0),
        Anchor::RightThird => (mw * 5.0 / 6.0 - w / 2.0, mh * 0.6 - h / 2.0),
        Anchor::BottomLeft => (m * 1.5, mh - h - m * 2.0),
    };
    // Inside the margin where it fits, inside the monitor in any case.
    let hold = |v: f64, room: f64| {
        let hi = (room - m).max(0.0);
        v.clamp(m.min(hi), hi).round().max(0.0)
    };
    (hold(x, mw - w) as i32, hold(y, mh - h) as i32, w as u32, h as u32)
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
    // Nothing that can be pressed, hovered, focused or read out: the
    // lock's zone is the only thing on the screen that takes anything.
    ("zone", "a zone (nothing of a face is pressed, hovered or focused)"),
    ("hints", "walking zones by keys"),
    ("focus", "the keyboard's focus"),
    ("play", "sound"),
    ("cursor", "the pointer"),
    ("pointer", "the pointer"),
    ("wheel", "the wheel"),
    ("scroll", "scrolling"),
    ("pinch", "gestures (a face takes no input)"),
    ("drag", "dragging"),
    ("local", "the pointer"),
    ("key", "the keyboard (keys go to the program alone)"),
    ("idle", "the person's idle time (input)"),
];

/// Properties a face may not set (`NAME:`): what makes a thing pressable,
/// focusable, a field, or tells it to assistive technology (the lock's
/// zone is the one thing a screen reader is told of).
const FORBIDDEN_PROPERTIES: &[(&str, &str)] = &[
    ("active", "a zone's `active:`"),
    ("carries", "something to drag out"),
    ("carry_icon", "something to drag out"),
    ("label", "a name for assistive technology"),
    ("agent", "assistive technology"),
    ("role", "a role for assistive technology"),
    ("value", "a value for assistive technology"),
    ("checked", "a checked state"),
    ("selected", "a selected state"),
    ("expanded", "an expanded state"),
    ("handle", "a handle"),
    ("yields", "a handle"),
    ("selectable", "selectable text"),
    ("selection", "selectable text"),
    ("link", "pressable links"),
    ("paste", "a text field"),
    ("placeholder", "a text field's placeholder"),
    ("secret", "a secret field"),
    ("passive", "a text field"),
];

/// Triggers a face may use: only those that come from what it is told.
const ALLOWED_TRIGGERS: &[&str] = &["change", "still"];

/// Words that make a scene draw by itself, again and again: a face that
/// uses one moves continuously and must say so (`motion = "continuous"`).
const MOVING: &[(&str, &str)] = &[
    ("time", "it reads `time`"),
    ("every", "a rule that runs `every` so often"),
    ("blink", "`blink`"),
    ("wave", "`wave`"),
    ("spin", "`spin`"),
    ("particles", "particles"),
];

/// What a face's text may not say: the words of a field, a login or an
/// unlock (a face that says "Password" elsewhere is pretending to be the
/// lock's zone), lower-cased.
const SPOOF_WORDS: &[&str] = &[
    "password",
    "passphrase",
    "passcode",
    "passwort",
    "mot de passe",
    "contraseña",
    "пароль",
    "unlock",
    "log in",
    "login",
    "sign in",
    "type your",
    "enter your",
];

/// Characters a field shows for what is typed.
const MASK_CHARS: &[char] = &[
    '•', '●', '∙', '·', '⬤', '○', '◦', '▪', '■', '*', '⚫', '⦁', '◉', '⏺', '⋅', '・', '·', '‧', '⁕', '✱', '✳',
];

/// A text a face may not show: a row of three or more mask characters
/// (spaces between them count for nothing), or the words of a login.
pub fn spoofs(text: &str) -> Option<String> {
    let mut run = 0;
    for c in text.chars() {
        if MASK_CHARS.contains(&c) {
            run += 1;
            if run >= 3 {
                return Some(format!(
                    "\"{text}\": a row of characters like a password field's (only the lock's own field shows what is typed)"
                ));
            }
        } else if !c.is_whitespace() {
            run = 0;
        }
    }
    let lower = text.to_lowercase();
    SPOOF_WORDS
        .iter()
        .find(|w| lower.contains(*w))
        .map(|w| format!("\"{text}\": a face does not say \"{w}\" (only the lock's own zone asks for the password)"))
}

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
    /// Why it draws by itself, again and again, if it does (the first
    /// place that says so).
    pub moves: Option<String>,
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
        if let Token::Text(text) = t
            && let Some(why) = spoofs(text)
        {
            return err(*line, why);
        }
        let Some(w) = word(t) else { continue };
        let first = w.split('.').next().unwrap_or(w);
        if w == "cursor.x" || w == "cursor.y" || w.ends_with(".cursor.x") || w.ends_with(".cursor.y") {
            return err(*line, "a face does not follow the pointer".into());
        }
        // The contract's own names (`zone.x`, `media.title`) are values the
        // face is told, not the constructs their first part names.
        let told = [LOCK_FACTS, LOCK_TEXTS, GREETER_FACTS, GREETER_TEXTS]
            .iter()
            .any(|names| names.contains(&w));
        if !told && let Some((_, why)) = FORBIDDEN.iter().find(|(f, _)| *f == first) {
            return err(*line, format!("a face holds layout and style only, not {why}"));
        }
        if next(1) == Some(&Token::Symbol(":".into()))
            && let Some((p, why)) = FORBIDDEN_PROPERTIES.iter().find(|(f, _)| *f == w)
        {
            return err(
                *line,
                format!("`{p}:`: a face takes no input and is told to nobody, not {why}"),
            );
        }
        if named.moves.is_none()
            && let Some((_, why)) = MOVING.iter().find(|(f, _)| *f == first)
        {
            named.moves = Some(format!("{path}:{line}: {why}"));
        }
        match w {
            "on" => {
                if let Some(Token::Word(trigger)) = next(1)
                    && !ALLOWED_TRIGGERS.contains(&trigger.as_str())
                {
                    let why = match trigger.as_str() {
                        "key" | "keyup" | "submit" => "keys go to the program alone, never to a face",
                        "press" | "double" | "release" | "hold" | "drag" | "scroll" | "pinch" | "enter" | "leave"
                        | "hover" | "away" | "drop" | "carry" => "a face takes no pointer",
                        "focus" | "blur" => "a face never has the keyboard",
                        "idle" => "a face is not told when the person last did something",
                        _ => "a face reacts only to what it is told (`on change`, `on still`)",
                    };
                    return err(*line, format!("`on {trigger}`: {why}"));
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

/// Checks a face's scene shader: the subset a face may use. Says whether
/// it reads the time (then the face moves by itself).
pub fn check_shader(src: &str, path: &str) -> Result<bool, String> {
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
    if words.iter().any(|w| w.ends_with(".pointer") || w.ends_with(".hovered")) {
        return Err(format!("{path}: a face's shader does not see the pointer"));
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
    Ok(words.iter().any(|w| w.ends_with(".time")))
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
    /// Why it draws by itself, again and again (`time`, particles, an
    /// animated picture, a shader that reads the time), if it does.
    pub moves: Option<String>,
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
                if named.moves.is_none() {
                    named.moves = n.moves;
                }
                named.pictures.extend(n.pictures);
                named.shaders.extend(n.shaders);
                named.scenes.extend(n.scenes);
                scenes.push(e.path.clone());
                files.push(e.path.clone());
            }
            scan::FileKind::Picture if ext(&e.path) != "svg" => {
                let bytes = fs::read(root.join(&e.path)).map_err(|err| format!("{rel}: {err}"))?;
                if named.moves.is_none() && animated(&bytes) {
                    named.moves = Some(format!("{rel}: an animated picture"));
                }
                files.push(e.path.clone());
            }
            scan::FileKind::Shader => {
                let src = fs::read_to_string(root.join(&e.path)).map_err(|err| format!("{rel}: {err}"))?;
                if check_shader(&src, &rel)? && named.moves.is_none() {
                    named.moves = Some(format!("{rel}: a shader that reads the time"));
                }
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
        moves: named.moves,
    })
}

/// Checks a face as the look declares it (`[lock]` or `[greeter]`): its
/// folder ([`check`]), and that a face that moves by itself says so
/// (`motion = "continuous"`), so that the lock can hold the others still.
pub fn check_declared(look_dir: &Path, face: &str, how: &ScreenFace) -> Result<Checked, String> {
    let c = check(look_dir, face)?;
    if how.motion == FaceMotion::Still
        && let Some(why) = &c.moves
    {
        return Err(format!(
            "{face}: it moves by itself ({why}) but does not say so: motion = \"continuous\" beside it (the lock then caps its frames and pauses it on battery)"
        ));
    }
    Ok(c)
}

/// Whether a picture's bytes are an animation: a PNG with an animation
/// control chunk (APNG) or a WebP with an animation chunk.
pub fn animated(bytes: &[u8]) -> bool {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        // Chunks: length, type, data, CRC; acTL comes before the first IDAT.
        let mut at = 8;
        while at + 8 <= bytes.len() {
            let len = u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]) as usize;
            let kind = &bytes[at + 4..at + 8];
            if kind == b"acTL" {
                return true;
            }
            if kind == b"IDAT" {
                return false;
            }
            at = at.saturating_add(12).saturating_add(len);
        }
        return false;
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        let mut at = 12;
        while at + 8 <= bytes.len() {
            let kind = &bytes[at..at + 4];
            let len = u32::from_le_bytes([bytes[at + 4], bytes[at + 5], bytes[at + 6], bytes[at + 7]]) as usize;
            if kind == b"ANIM" || kind == b"ANMF" {
                return true;
            }
            at = at.saturating_add(8).saturating_add(len + (len & 1));
        }
    }
    false
}

/// Checks that a look's face is the system's as installed by root: the
/// look's folder, its `look.toml`, and every folder and file of its face's
/// folder owned by `owner` (root, uid 0, for the login screen) and
/// writable by nobody else, with no link anywhere; and every folder from
/// `/` down to the look's owned by root or `owner` and writable by nobody
/// else (or sticky, as `/tmp`: nobody else can then move what is in it).
/// A face of a folder a user can write is never shown on the login screen,
/// whatever it holds.
pub fn check_owned(look_dir: &Path, face: &str, owner: u32) -> Result<(), String> {
    use std::os::unix::fs::MetadataExt;
    let above = |p: &Path| -> Result<(), String> {
        let m = fs::symlink_metadata(p).map_err(|e| format!("{}: {e}", p.display()))?;
        if m.file_type().is_symlink() {
            return Err(format!("{}: a link (a folder above the look)", p.display()));
        }
        if m.uid() != 0 && m.uid() != owner {
            return Err(format!(
                "{}: owned by uid {} (a folder above the look)",
                p.display(),
                m.uid()
            ));
        }
        if m.mode() & 0o022 != 0 && m.mode() & 0o1000 == 0 {
            return Err(format!(
                "{}: writable by others (mode {:o}) (a folder above the look)",
                p.display(),
                m.mode() & 0o7777
            ));
        }
        Ok(())
    };
    let check = |p: &Path, what: &str| -> Result<(), String> {
        let m = fs::symlink_metadata(p).map_err(|e| format!("{}: {e}", p.display()))?;
        if m.file_type().is_symlink() {
            return Err(format!("{}: a link ({what})", p.display()));
        }
        if m.uid() != owner {
            return Err(format!(
                "{}: owned by uid {}, not {owner} ({what})",
                p.display(),
                m.uid()
            ));
        }
        // Writable by its group or by anyone: not the administrator's alone.
        if m.mode() & 0o022 != 0 {
            return Err(format!(
                "{}: writable by others (mode {:o}) ({what})",
                p.display(),
                m.mode() & 0o7777
            ));
        }
        Ok(())
    };
    if !look_dir.is_absolute() {
        return Err(format!("{}: not an absolute path", look_dir.display()));
    }
    for a in look_dir.ancestors().skip(1).collect::<Vec<_>>().into_iter().rev() {
        above(a)?;
    }
    check(look_dir, "the look's folder")?;
    check(&look_dir.join("look.toml"), "the look's manifest")?;
    let folder = face.rsplit_once('/').map_or("", |(d, _)| d);
    let root = look_dir.join(folder);
    let mut todo = vec![root];
    let mut seen = 0usize;
    while let Some(d) = todo.pop() {
        check(&d, "the face's folder")?;
        for entry in fs::read_dir(&d).map_err(|e| format!("{}: {e}", d.display()))? {
            let entry = entry.map_err(|e| format!("{}: {e}", d.display()))?;
            seen += 1;
            if seen > MAX_FILES * 4 {
                return Err(format!("{}: too many files", d.display()));
            }
            let p = entry.path();
            let kind = entry.file_type().map_err(|e| format!("{}: {e}", p.display()))?;
            if kind.is_dir() {
                todo.push(p);
            } else {
                check(&p, "a file of the face")?;
            }
        }
    }
    Ok(())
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
        refused("scene F { on change x { launch \"foot\" } }", "launching");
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

    /// Nothing of a face can be pressed, hovered, focused or told to
    /// assistive technology, and nothing reads the pointer or the keyboard.
    #[test]
    fn nothing_of_a_face_takes_input_or_can_be_focused() {
        for (src, why) in [
            ("scene F { zone box hit { from: 0, 0; size: 9, 9 } }", "a zone"),
            ("scene F { on press hit { x: 1 } }", "no pointer"),
            ("scene F { on hover hit for 300ms { x: 1 } }", "no pointer"),
            ("scene F { on enter hit { x: 1 } }", "no pointer"),
            ("scene F { on drag hit { x: 1 } }", "no pointer"),
            ("scene F { on scroll hit { x: 1 } }", "no pointer"),
            ("scene F { on keyup space { x: 1 } }", "keys go to the program"),
            ("scene F { on focus { x: 1 } }", "never has the keyboard"),
            ("scene F { on idle for 5s { x: 1 } }", "last did something"),
            ("scene F { on drop hit { x: 1 } }", "no pointer"),
            ("scene F { on chosen { x: 1 } }", "only to what it is told"),
            ("scene F { box { from: 0, 0; size: 9, 9; cursor: pointer } }", "pointer"),
            ("scene F { box { from: 0, 0; size: 9, 9; active: true } }", "active:"),
            ("scene F { box { from: 0, 0; size: 9, 9; label: \"x\" } }", "label:"),
            ("scene F { box { from: 0, 0; size: 9, 9; role: button } }", "role:"),
            ("scene F { text t { at: 0, 0; selectable: true } }", "selectable:"),
            ("scene F { let w = wheel.y }", "wheel"),
            ("scene F { let k = key.ctrl }", "keyboard"),
            ("scene F { let d = drag.dx }", "dragging"),
            ("scene F { let s = scroll.dy }", "scrolling"),
            ("scene F { let i = input.idle }", "text field"),
            ("scene F { hints walk { keys: \"asdf\" } }", "walking zones"),
            ("scene F { on change x { focus hit } }", "focus"),
            ("scene F { on change x { play \"ding.ogg\" } }", "sound"),
        ] {
            refused(src, why);
        }
        // What a face reacts to: what it is told.
        ok(
            "scene F { fact x = 0\n prop y = 0 ~calm\n on change x { impulse y 4 }\n on still x for 2s { impulse y -4 } }",
        );
        // Every name of the contract may be declared and used, though its
        // first part (`zone`, `media`) names a construct a face may not use.
        let mut all = String::from("scene F {\n");
        for n in LOCK_FACTS.iter().chain(GREETER_FACTS) {
            all.push_str(&format!("    fact {n} = 0\n    box {{ from: {n}, 0; size: 1, 1 }}\n"));
        }
        for n in LOCK_TEXTS.iter().chain(GREETER_TEXTS) {
            all.push_str(&format!("    text {n} = \"\"\n"));
        }
        all.push('}');
        ok(&all);
        refused("scene F { let z = zone }", "a zone");
    }

    /// A face cannot pretend to be the lock's zone in words or in dots.
    #[test]
    fn a_face_does_not_pretend_to_be_the_field() {
        for (src, why) in [
            ("scene F { text \"••••••\" { at: 0, 0 } }", "password field"),
            ("scene F { text \"● ● ● ●\" { at: 0, 0 } }", "password field"),
            ("scene F { text \"***\" { at: 0, 0 } }", "password field"),
            ("scene F { text \"Password\" { at: 0, 0 } }", "password"),
            ("scene F { text \"Type your PASSWORD here\" { at: 0, 0 } }", "password"),
            ("scene F { text \"Enter unlocks\" { at: 0, 0 } }", "unlock"),
            ("scene F { text \"Log in\" { at: 0, 0 } }", "log in"),
            ("scene F { text \"Пароль\" { at: 0, 0 } }", "пароль"),
        ] {
            refused(src, why);
        }
        assert_eq!(spoofs("12:04 · Monday · 9 December"), None);
        assert_eq!(spoofs("Battery 87 %"), None);
        assert!(spoofs("a • b •• c").is_none(), "spread out, not a row");
    }

    /// A face that draws by itself is found, and must say so.
    #[test]
    fn a_face_that_moves_says_so() {
        for (src, why) in [
            ("scene F { box { from: sin(time) * 9, 0; size: 9, 9 } }", "time"),
            ("scene F { every 2s { impulse y 1 } }", "every"),
            ("scene F { particles { at: 0, 0; count: 9 } }", "particles"),
            ("scene F { group { spin: 9 } }", "spin"),
        ] {
            let n = check_scene(src, "f.scn").unwrap();
            assert!(
                n.moves.as_deref().is_some_and(|m| m.contains(why)),
                "{src}: {:?}",
                n.moves
            );
        }
        assert_eq!(check_scene(PLAIN, "f.scn").unwrap().moves, None);
        let t = tempfile::tempdir().unwrap();
        let d = t.path();
        write(
            d,
            "face/lock.scn",
            PLAIN
                .replace("text clock_text {", "text clock_text { opacity: fract(time);")
                .as_bytes(),
        );
        write(d, "face/back.png", PNG);
        let still = ScreenFace {
            face: Some("face/lock.scn".into()),
            ..ScreenFace::default()
        };
        let e = check_declared(d, "face/lock.scn", &still).unwrap_err();
        assert!(e.contains("motion = \"continuous\""), "{e}");
        let moving = ScreenFace {
            motion: FaceMotion::Continuous,
            ..still.clone()
        };
        assert!(check_declared(d, "face/lock.scn", &moving).is_ok());
        // A shader that reads the time, and an animated picture.
        write(d, "face/lock.scn", PLAIN.as_bytes());
        assert!(check_declared(d, "face/lock.scn", &still).is_ok());
        write(
            d,
            "face/s.wgsl",
            b"fn shade(s: Shader) -> vec4<f32> { return vec4<f32>(fract(s.time), 0.0, 0.0, 1.0); }",
        );
        assert!(check_declared(d, "face/lock.scn", &still).unwrap_err().contains("time"));
        fs::remove_file(d.join("face/s.wgsl")).unwrap();
        let still_png = [
            &b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR"[..],
            &[0; 17],
            b"\0\0\0\0IDAT\0\0\0\0",
        ]
        .concat();
        let apng = [
            &b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR"[..],
            &[0; 17],
            b"\0\0\0\x08acTL",
            &[0; 12],
        ]
        .concat();
        assert!(animated(&apng));
        assert!(!animated(&still_png));
        assert!(!animated(PNG));
        write(d, "face/back.png", &apng);
        assert!(
            check_declared(d, "face/lock.scn", &still)
                .unwrap_err()
                .contains("animated")
        );
        let webp = b"RIFF\x1a\0\0\0WEBPVP8X\x0a\0\0\0\x02\0\0\0\0\0\0\0\0\0ANIM\x06\0\0\0\0\0\0\0\0\0";
        assert!(animated(webp));
    }

    /// The login screen's rule: the look's folder and the face's files are
    /// the owner's alone (root's, where it runs), and nothing above them can
    /// be written by anyone else.
    #[test]
    fn a_face_writable_by_others_is_not_the_systems() {
        use std::os::unix::fs::PermissionsExt;
        // SAFETY: getuid cannot fail.
        let me = unsafe { libc::getuid() };
        let t = tempfile::tempdir().unwrap();
        let d = t.path().join("night");
        write(&d, "look.toml", b"[look]\n");
        write(&d, "face/lock.scn", PLAIN.as_bytes());
        write(&d, "face/back.png", PNG);
        let mode = |p: &Path, m: u32| fs::set_permissions(p, fs::Permissions::from_mode(m)).unwrap();
        for p in [&d, &d.join("face")] {
            mode(p, 0o755);
        }
        for p in [d.join("look.toml"), d.join("face/lock.scn"), d.join("face/back.png")] {
            mode(&p, 0o644);
        }
        mode(t.path(), 0o755);
        check_owned(&d, "face/lock.scn", me).unwrap();
        // Another owner (root's rule, for a folder a user owns).
        if me != 0 {
            assert!(
                check_owned(&d, "face/lock.scn", 0)
                    .unwrap_err()
                    .contains("owned by uid")
            );
        }
        // A file anyone can write; a folder its group can write; a link.
        mode(&d.join("face/back.png"), 0o666);
        assert!(
            check_owned(&d, "face/lock.scn", me)
                .unwrap_err()
                .contains("writable by others")
        );
        mode(&d.join("face/back.png"), 0o644);
        mode(&d.join("face"), 0o775);
        assert!(
            check_owned(&d, "face/lock.scn", me)
                .unwrap_err()
                .contains("writable by others")
        );
        mode(&d.join("face"), 0o755);
        std::os::unix::fs::symlink("/etc/hostname", d.join("face/linked.png")).unwrap();
        assert!(check_owned(&d, "face/lock.scn", me).unwrap_err().contains("a link"));
        fs::remove_file(d.join("face/linked.png")).unwrap();
        // A folder above the look that others can write (not sticky).
        mode(t.path(), 0o777);
        assert!(
            check_owned(&d, "face/lock.scn", me)
                .unwrap_err()
                .contains("above the look")
        );
        mode(t.path(), 0o1777);
        check_owned(&d, "face/lock.scn", me).unwrap();
        mode(t.path(), 0o755);
        assert!(check_owned(Path::new("night"), "face/lock.scn", me).is_err());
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
    fn every_anchor_keeps_the_zone_on_the_monitor() {
        // The lock's zone, medium, at 11 pt, in the middle: centred across,
        // below the middle.
        let zone = zone_size(ZoneSize::Medium, 11.0);
        assert_eq!(zone, (360.0, 132.0));
        let (x, y, w, h) = place(Anchor::Center, (1280, 720), zone);
        assert_eq!((w, h), (360, 132));
        assert_eq!(x, (1280 - 360) / 2);
        assert!(y > 360 && y as u32 + h < 720, "{y}");
        // The thirds and the corner: where they say, apart from each other.
        let (lx, ..) = place(Anchor::LeftThird, (1920, 1080), zone);
        let (rx, ..) = place(Anchor::RightThird, (1920, 1080), zone);
        let (bx, by, ..) = place(Anchor::BottomLeft, (1920, 1080), zone);
        assert!(lx + 360 <= 640 && rx >= 1280, "{lx} {rx}");
        assert!(bx < 200 && by as u32 + 132 < 1080 && by > 800, "{bx} {by}");
        // Bigger text, a bigger zone; a small monitor, a zone that fits;
        // monitors far too small for it: placed, never a panic.
        assert_eq!(zone_size(ZoneSize::Large, 22.0), (880.0, 264.0));
        for anchor in Anchor::ALL {
            for m in [(1280, 720), (300, 200), (1, 1), (10, 10), (3840, 2160)] {
                let (x, y, w, h) = place(anchor, m, zone_size(ZoneSize::Large, 22.0));
                assert!(x >= 0 && y >= 0, "{anchor:?} {m:?}");
                assert!(
                    x as u32 + w <= m.0.max(1) && y as u32 + h <= m.1.max(1),
                    "{anchor:?} {m:?}: {x} {y} {w} {h}"
                );
            }
        }
    }
}
