//! What a plugin's folder holds, checked against its manifest
//! (victi-session's docs/plugins.md, §3 and §4.5): only the kinds of files
//! a plugin may have, the files it names, no executable, and no literal
//! colour, font or size in its Luau.

use std::collections::BTreeSet;
use std::path::Path;

use super::manifest::Manifest;
use crate::package::{self, Caps, Entry};

/// A plugin's caps.
pub const CAPS: Caps = Caps {
    file: 16 * 1024 * 1024,
    total: 32 * 1024 * 1024,
    entries: 512,
    what: "plugin",
};
/// The largest Luau file.
pub const MAX_LUAU: u64 = 1024 * 1024;

/// Table fields a plugin may not set: the look's.
pub const STYLE_FIELDS: [&str; 8] = [
    "color",
    "colour",
    "background",
    "font",
    "family",
    "radius",
    "corner",
    "size_px",
];

/// What a check of a folder found.
#[derive(Debug, Clone)]
pub struct Findings {
    pub entries: Vec<Entry>,
    pub hash: String,
    /// The permissions' lines (what approvals keep).
    pub asks: BTreeSet<String>,
    /// Warnings a person should see (never a reason to refuse).
    pub notes: Vec<String>,
}

fn ext(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default()
}

/// Checks a plugin's folder against its manifest.
pub fn check_dir(dir: &Path, m: &Manifest) -> Result<Findings, String> {
    let entries = package::walk(dir, &CAPS)?;
    for (what, p) in m.named_files() {
        if !entries.iter().any(|e| e.path == p) {
            return Err(format!("{what}: \"{p}\" is not in the plugin"));
        }
    }
    let mut notes = Vec::new();
    for e in &entries {
        if package::is_package_file(&e.path) {
            continue;
        }
        if e.executable {
            return Err(format!("{}: executable (a plugin holds no programs)", e.path));
        }
        let name = e.path.rsplit('/').next().unwrap_or(&e.path);
        match ext(&e.path).as_str() {
            _ if e.path == "plugin.toml" => {}
            "luau" => {
                if e.size > MAX_LUAU {
                    return Err(format!("{}: a Luau file larger than 1 MiB", e.path));
                }
                let text = std::fs::read_to_string(dir.join(&e.path)).map_err(|err| format!("{}: {err}", e.path))?;
                check_luau(&text).map_err(|why| format!("{}: {why}", e.path))?;
            }
            "png" | "jpg" | "jpeg" | "webp" => {
                crate::look::scan::file_kind(dir, e)?;
            }
            "svg" => {
                let head = std::fs::read(dir.join(&e.path)).map_err(|err| format!("{}: {err}", e.path))?;
                let t = String::from_utf8_lossy(&head[..head.len().min(4096)]).to_ascii_lowercase();
                if !t.contains("<svg") || t.contains("<script") {
                    return Err(format!("{}: not an SVG picture without scripts", e.path));
                }
            }
            "md" | "txt" | "json" | "toml" => {}
            "" if matches!(
                name,
                "README" | "LICENSE" | "LICENCE" | "COPYING" | "AUTHORS" | "NOTICE"
            ) => {}
            "scn" | "plm" => {
                return Err(format!(
                    "{}: a scene; a plugin draws nothing, it hands the look data (docs/plugins.md, §4)",
                    e.path
                ));
            }
            "wgsl" => return Err(format!("{}: a shader; a plugin has no effects", e.path)),
            "ttf" | "otf" | "woff" | "woff2" => {
                return Err(format!("{}: a font; a plugin's text is in the look's fonts", e.path));
            }
            _ => {
                return Err(format!(
                    "{}: not a kind of file a plugin may hold (Luau, pictures, text, JSON, TOML)",
                    e.path
                ));
            }
        }
    }
    if m.shell.is_some() && m.permissions.clipboard_history {
        notes.push("it asks to read your clipboard history".into());
    }
    let hash = package::content_hash(dir, &entries)?;
    Ok(Findings {
        entries,
        hash,
        asks: m.permissions.lines(),
        notes,
    })
}

/// A Luau text split into its code (strings and comments blanked out, so
/// what is looked for is never found inside them) and its string literals.
pub fn lex(text: &str) -> (String, Vec<String>) {
    let b: Vec<char> = text.chars().collect();
    let mut code = String::with_capacity(text.len());
    let mut strings = Vec::new();
    let mut i = 0;
    // `[[`, `[=[`…: the number of `=`, if a long bracket opens at `at`.
    let long_open = |at: usize| -> Option<usize> {
        if b.get(at) != Some(&'[') {
            return None;
        }
        let mut k = at + 1;
        while b.get(k) == Some(&'=') {
            k += 1;
        }
        (b.get(k) == Some(&'[')).then_some(k - at - 1)
    };
    let long_close = |from: usize, level: usize| -> (usize, usize) {
        // (where the content ends, where after the close)
        let mut k = from;
        while k < b.len() {
            if b[k] == ']' {
                let mut j = k + 1;
                let mut n = 0;
                while b.get(j) == Some(&'=') {
                    j += 1;
                    n += 1;
                }
                if n == level && b.get(j) == Some(&']') {
                    return (k, j + 1);
                }
            }
            k += 1;
        }
        (b.len(), b.len())
    };
    while i < b.len() {
        let c = b[i];
        if c == '-' && b.get(i + 1) == Some(&'-') {
            if let Some(level) = long_open(i + 2) {
                let (_, after) = long_close(i + 4 + level, level);
                i = after;
            } else {
                while i < b.len() && b[i] != '\n' {
                    i += 1;
                }
            }
            code.push(' ');
            continue;
        }
        if let Some(level) = long_open(i) {
            let start = i + 2 + level;
            let (end, after) = long_close(start, level);
            strings.push(b[start..end].iter().collect());
            code.push_str("\"\"");
            i = after;
            continue;
        }
        if c == '"' || c == '\'' || c == '`' {
            let mut s = String::new();
            i += 1;
            while i < b.len() && b[i] != c && b[i] != '\n' {
                if b[i] == '\\' && i + 1 < b.len() {
                    s.push(b[i + 1]);
                    i += 2;
                    continue;
                }
                s.push(b[i]);
                i += 1;
            }
            i += 1;
            strings.push(s);
            code.push_str("\"\"");
            continue;
        }
        code.push(c);
        i += 1;
    }
    (code, strings)
}

/// Whether a text is written as a colour.
pub fn is_colour(s: &str) -> bool {
    let t = s.trim();
    if let Some(hex) = t.strip_prefix('#') {
        return matches!(hex.len(), 3 | 4 | 6 | 8) && hex.bytes().all(|b| b.is_ascii_hexdigit());
    }
    let l = t.to_ascii_lowercase();
    ["rgb(", "rgba(", "hsl(", "hsla(", "oklch(", "lab("]
        .iter()
        .any(|p| l.contains(p))
}

/// Refuses a Luau text that writes a colour, or sets a field of the
/// look's (a colour, a font, a radius, a size in pixels), or names an icon
/// the kit does not have.
pub fn check_luau(text: &str) -> Result<(), String> {
    let line_of = |needle_at: usize, code: &str| code[..needle_at].matches('\n').count() + 1;
    let (code, strings) = lex(text);
    if let Some(s) = strings.iter().find(|s| is_colour(s)) {
        return Err(format!(
            "writes the colour \"{s}\": a plugin's colours are the look's (tone = \"accent\", \"warning\"…)"
        ));
    }
    for field in STYLE_FIELDS {
        let mut from = 0;
        while let Some(i) = code[from..].find(field) {
            let at = from + i;
            from = at + field.len();
            let before = code[..at].chars().next_back();
            let after = &code[at + field.len()..];
            if before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
                continue;
            }
            if after.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_') {
                continue;
            }
            let rest = after.trim_start();
            if !rest.starts_with('=') || rest.starts_with("==") {
                continue;
            }
            // `local font = …` names a variable of its own: not a field.
            let prefix = code[..at].trim_end();
            if let Some(head) = prefix.strip_suffix("local")
                && !head.ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
            {
                continue;
            }
            return Err(format!(
                "line {}: sets \"{field}\"; colours, fonts and sizes are the look's (docs/plugins.md, §4.5)",
                line_of(at, &code)
            ));
        }
    }
    // `icon = "name"` with a literal: a name of the kit's set. Every `""`
    // of the code is a string blanked out, in the order of `strings`.
    for (si, (p, _)) in code.match_indices("\"\"").enumerate() {
        let t = code[..p].trim_end();
        let Some(t) = t.strip_suffix('=') else { continue };
        if t.ends_with(['=', '~', '<', '>']) {
            continue;
        }
        let t = t.trim_end();
        let Some(head) = t.strip_suffix("icon") else { continue };
        if head.ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_') {
            continue;
        }
        if let Some(name) = strings.get(si)
            && !super::icons::known(name)
        {
            return Err(format!(
                "the icon \"{name}\" is not one of the kit's: {}",
                super::icons::names()
            ));
        }
    }
    Ok(())
}
