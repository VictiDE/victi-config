//! A style's values written into the shell's design system
//! (`lib/tokens.scn`, `lib/theme.scn`, `lib/glass.scn`, `lib/materials.scn`).
//!
//! A look may set a `let` or a `spring` of those files whose value there is
//! **one literal** (a number, a percentage, a colour; a spring's two
//! numbers), to a literal of the same kind. The line is rewritten in place
//! (its comment kept, so line numbers and explanations stay). Nothing else
//! of a scene file can be changed by a style, so a style carries no logic.

use std::collections::BTreeMap;

use super::manifest::Style;

/// The colour roles `[style.colors]` sets: `ROLE_dark` and `ROLE_light` of
/// `lib/theme.scn`.
pub const COLOR_ROLES: [&str; 13] = [
    "fg",
    "fg_2",
    "fg_3",
    "ink",
    "edge_line",
    "bg",
    "surface_0",
    "surface_1",
    "surface_2",
    "tone_danger",
    "tone_warning",
    "tone_success",
    "frame_surface",
];

/// The shell's files a style writes into, by its tables.
pub const FILES: [(&str, &str); 4] = [
    ("tokens", "lib/tokens.scn"),
    ("glass", "lib/glass.scn"),
    ("theme", "lib/theme.scn"),
    ("materials", "lib/materials.scn"),
];

/// A literal value.
#[derive(Debug, Clone, PartialEq)]
pub enum Literal {
    Number(f64),
    Percent(f64),
    Color(String),
    Spring(f64, f64),
}

/// What kind of literal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LitKind {
    Number,
    Percent,
    Color,
    Spring,
}

impl LitKind {
    pub fn name(self) -> &'static str {
        match self {
            LitKind::Number => "a number",
            LitKind::Percent => "a percentage (\"40%\")",
            LitKind::Color => "a colour (\"#rrggbb\")",
            LitKind::Spring => "a spring ([stiffness, damping])",
        }
    }
}

fn number(s: &str) -> Option<f64> {
    let t = s.trim();
    let body = t.strip_prefix('-').unwrap_or(t);
    if body.is_empty() || !body.bytes().all(|b| b.is_ascii_digit() || b == b'.') || body.matches('.').count() > 1 {
        return None;
    }
    if body.starts_with('.') || body.ends_with('.') {
        return None;
    }
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

fn fmt_number(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e12 {
        format!("{}", v as i64)
    } else {
        let s = format!("{v:.4}");
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    }
}

impl Literal {
    pub fn kind(&self) -> LitKind {
        match self {
            Literal::Number(_) => LitKind::Number,
            Literal::Percent(_) => LitKind::Percent,
            Literal::Color(_) => LitKind::Color,
            Literal::Spring(..) => LitKind::Spring,
        }
    }

    /// A value of `look.toml`: a number, `"40%"`, `"#rrggbb"`, `[k, d]`.
    pub fn from_toml(v: &toml::Value) -> Result<Literal, String> {
        match v {
            toml::Value::Integer(i) => Ok(Literal::Number(*i as f64)),
            toml::Value::Float(f) if f.is_finite() => Ok(Literal::Number(*f)),
            toml::Value::String(s) => Literal::from_text(s)
                .ok_or_else(|| format!("\"{s}\" is not a number, a percentage (\"40%\") or a colour (\"#rrggbb\")")),
            toml::Value::Array(a) if a.len() == 2 => {
                let n = |v: &toml::Value| v.as_float().or_else(|| v.as_integer().map(|i| i as f64));
                match (n(&a[0]), n(&a[1])) {
                    (Some(k), Some(d)) if k > 0.0 && k <= 100000.0 && (0.0..=10000.0).contains(&d) => {
                        Ok(Literal::Spring(k, d))
                    }
                    _ => Err("a spring is [stiffness, damping], two positive numbers".into()),
                }
            }
            _ => Err("expected a number, \"40%\", \"#rrggbb\" or [stiffness, damping]".into()),
        }
    }

    /// A literal as a scene writes it (or a value string of look.toml).
    pub fn from_text(s: &str) -> Option<Literal> {
        let t = s.trim();
        if let Some(hex) = t.strip_prefix('#') {
            let ok = matches!(hex.len(), 3 | 6 | 8) && hex.bytes().all(|b| b.is_ascii_hexdigit());
            return ok.then(|| Literal::Color(format!("#{}", hex.to_ascii_lowercase())));
        }
        if let Some(p) = t.strip_suffix('%') {
            return number(p).map(Literal::Percent);
        }
        if let Some((a, b)) = t.split_once(',') {
            return Some(Literal::Spring(number(a)?, number(b)?));
        }
        number(t).map(Literal::Number)
    }

    /// As the scene file writes it.
    pub fn to_scene(&self) -> String {
        match self {
            Literal::Number(v) => fmt_number(*v),
            Literal::Percent(v) => format!("{}%", fmt_number(*v)),
            Literal::Color(c) => c.clone(),
            Literal::Spring(k, d) => format!("{}, {}", fmt_number(*k), fmt_number(*d)),
        }
    }
}

/// A name of a scene file: letters, digits and `_`, not starting with a digit.
pub fn valid_name(n: &str) -> bool {
    !n.is_empty()
        && n.len() <= 64
        && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && !n.as_bytes()[0].is_ascii_digit()
}

/// One settable line: its index, where its value starts and ends, its kind.
struct Slot {
    line: usize,
    start: usize,
    end: usize,
    kind: LitKind,
}

/// The text of a line before its `//` comment (outside strings).
fn code_end(line: &str) -> usize {
    let b = line.as_bytes();
    let mut in_str = false;
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'"' => in_str = !in_str,
            b'/' if !in_str && i + 1 < b.len() && b[i + 1] == b'/' => return i,
            _ => {}
        }
        i += 1;
    }
    b.len()
}

/// The settable `let`s and `spring`s of a library or part file (those at
/// its top level whose value is one literal), by name.
fn slots(text: &str) -> BTreeMap<String, Slot> {
    let mut out = BTreeMap::new();
    let mut depth: i32 = 0;
    for (i, line) in text.lines().enumerate() {
        let code = &line[..code_end(line)];
        let before = depth;
        let mut in_str = false;
        for c in code.chars() {
            match c {
                '"' => in_str = !in_str,
                '{' if !in_str => depth += 1,
                '}' if !in_str => depth -= 1,
                _ => {}
            }
        }
        if before != 1 {
            continue;
        }
        let trimmed = code.trim_start();
        let indent = code.len() - trimmed.len();
        let (word, spring) = if let Some(r) = trimmed.strip_prefix("let ") {
            (r, false)
        } else if let Some(r) = trimmed.strip_prefix("spring ") {
            (r, true)
        } else {
            continue;
        };
        let Some((name, value)) = word.split_once('=') else {
            continue;
        };
        let name = name.trim();
        if !valid_name(name) {
            continue;
        }
        let value_trim = value.trim();
        let Some(lit) = Literal::from_text(value_trim) else {
            continue;
        };
        let kind = lit.kind();
        if spring != (kind == LitKind::Spring) {
            continue;
        }
        // Where the value is in the line.
        let head = indent + if spring { "spring ".len() } else { "let ".len() } + word.find('=').unwrap_or(0) + 1;
        let lead = value.len() - value.trim_start().len();
        let start = head + lead;
        let end = start + value_trim.len();
        out.insert(
            name.to_owned(),
            Slot {
                line: i,
                start,
                end,
                kind,
            },
        );
    }
    out
}

/// The names a style may set in `text`, with their kinds.
pub fn settable(text: &str) -> BTreeMap<String, LitKind> {
    slots(text).into_iter().map(|(n, s)| (n, s.kind)).collect()
}

/// `text` with each value of `set` written in. Every name must be settable
/// there, with a literal of its kind.
pub fn rewrite(text: &str, set: &BTreeMap<String, Literal>) -> Result<String, String> {
    if set.is_empty() {
        return Ok(text.to_owned());
    }
    let slots = slots(text);
    let mut by_line: BTreeMap<usize, (&Slot, String)> = BTreeMap::new();
    for (name, lit) in set {
        let slot = slots.get(name).ok_or_else(|| format!("{name}: no such value to set"))?;
        let want = slot.kind;
        let lit = match (want, lit) {
            // A whole number where a percentage is is read as one (`tint = 40`).
            (LitKind::Percent, Literal::Number(v)) => Literal::Percent(*v),
            _ => lit.clone(),
        };
        if lit.kind() != want {
            return Err(format!("{name}: expected {}", want.name()));
        }
        by_line.insert(slot.line, (slot, lit.to_scene()));
    }
    let mut out = String::with_capacity(text.len() + 64);
    for (i, line) in text.split_inclusive('\n').enumerate() {
        match by_line.get(&i) {
            Some((slot, value)) => {
                out.push_str(&line[..slot.start]);
                out.push_str(value);
                out.push_str(&line[slot.end..]);
            }
            None => out.push_str(line),
        }
    }
    Ok(out)
}

/// A style's values, by the shell file they go into (`lib/tokens.scn` …):
/// `[style.colors]` as `ROLE_dark` and `ROLE_light` of `lib/theme.scn`.
pub fn overrides(style: &Style) -> Result<BTreeMap<&'static str, BTreeMap<String, Literal>>, String> {
    let mut out: BTreeMap<&'static str, BTreeMap<String, Literal>> = BTreeMap::new();
    for (table, file) in FILES {
        let map = match table {
            "tokens" => &style.tokens,
            "glass" => &style.glass,
            "theme" => &style.theme,
            _ => &style.materials,
        };
        for (name, v) in map {
            let lit = Literal::from_toml(v).map_err(|e| format!("style.{table}.{name}: {e}"))?;
            out.entry(file).or_default().insert(name.clone(), lit);
        }
    }
    for (role, c) in &style.colors {
        let theme = out.entry("lib/theme.scn").or_default();
        theme.insert(format!("{role}_dark"), Literal::Color(c.dark().to_ascii_lowercase()));
        theme.insert(format!("{role}_light"), Literal::Color(c.light().to_ascii_lowercase()));
    }
    Ok(out)
}

/// Writes a style into a copy of the shell's scenes at `tree` (its `lib/`
/// files rewritten in place). Errors name the file and the value.
pub fn apply_to_tree(tree: &std::path::Path, style: &Style) -> Result<(), String> {
    for (file, set) in overrides(style)? {
        let path = tree.join(file);
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let new = rewrite(&text, &set).map_err(|e| format!("{file}: {e}"))?;
        std::fs::write(&path, new).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIB: &str = "language 0.9\nlibrary Tokens {\n    let radius = 10   // a radius\n    let tint = 22%\n    let ink = #aabbcc\n    let both = if(a, 1, 2)\n    spring fast = 900, 60\n    component X(w: number) {\n        let radius_inner = 4\n    }\n}\n";

    #[test]
    fn only_top_level_literals_are_settable() {
        let s = settable(LIB);
        assert_eq!(s.get("radius"), Some(&LitKind::Number));
        assert_eq!(s.get("tint"), Some(&LitKind::Percent));
        assert_eq!(s.get("ink"), Some(&LitKind::Color));
        assert_eq!(s.get("fast"), Some(&LitKind::Spring));
        assert!(!s.contains_key("both"), "an expression is not settable");
        assert!(!s.contains_key("radius_inner"), "a component's let is not settable");
    }

    #[test]
    fn values_are_written_in_place_with_their_comments() {
        let mut set = BTreeMap::new();
        set.insert("radius".to_owned(), Literal::Number(4.0));
        set.insert("tint".to_owned(), Literal::Number(48.0));
        set.insert("ink".to_owned(), Literal::Color("#112233".into()));
        set.insert("fast".to_owned(), Literal::Spring(1200.0, 69.3));
        let out = rewrite(LIB, &set).unwrap();
        assert!(out.contains("    let radius = 4   // a radius\n"), "{out}");
        assert!(out.contains("    let tint = 48%\n"));
        assert!(out.contains("    let ink = #112233\n"));
        assert!(out.contains("    spring fast = 1200, 69.3\n"));
        assert_eq!(out.lines().count(), LIB.lines().count());
        assert!(out.contains("let both = if(a, 1, 2)"));
    }

    #[test]
    fn a_wrong_name_or_kind_is_refused() {
        let mut set = BTreeMap::new();
        set.insert("both".to_owned(), Literal::Number(1.0));
        assert!(rewrite(LIB, &set).unwrap_err().contains("no such value"));
        let mut set = BTreeMap::new();
        set.insert("radius".to_owned(), Literal::Color("#000000".into()));
        assert!(rewrite(LIB, &set).unwrap_err().contains("expected a number"));
        let mut set = BTreeMap::new();
        set.insert("fast".to_owned(), Literal::Number(3.0));
        assert!(rewrite(LIB, &set).is_err());
    }

    #[test]
    fn literals_read_from_look_toml() {
        assert_eq!(
            Literal::from_toml(&toml::Value::Integer(4)).unwrap(),
            Literal::Number(4.0)
        );
        assert_eq!(
            Literal::from_toml(&toml::Value::String("40%".into())).unwrap(),
            Literal::Percent(40.0)
        );
        assert_eq!(
            Literal::from_toml(&toml::Value::String("#ABCDEF".into())).unwrap(),
            Literal::Color("#abcdef".into())
        );
        assert!(Literal::from_toml(&toml::Value::String("if(x, 1, 2)".into())).is_err());
        assert!(Literal::from_toml(&toml::Value::String("1; run(\"sh\")".into())).is_err());
        assert!(Literal::from_toml(&toml::Value::Boolean(true)).is_err());
    }
}
