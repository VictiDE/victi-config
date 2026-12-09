//! Effect shaders: WGSL a look (or a plugin granted `window-effects`) gives
//! the compositor for fixed hook points, as data. No code of the look runs
//! per frame: limen draws the hook's picture through the shader, with fixed
//! inputs (limen-protocols' `effects`, limen's `docs/animation-shaders.md`).
//!
//! - [`Declared`]: `[effects.HOOK]` of a look's `look.toml` (or a plugin's
//!   manifest): the shader file in the package, its timing, its numbers
//!   (literals, or options of the package: [`crate::options`]), the windows
//!   it applies to (window-rule patterns), and for a deformation its grid
//!   and springs.
//! - [`Plan`]: what the shell writes for the compositor once a look is
//!   applied (absolute paths, numbers resolved, the look's palette), read by
//!   limen (`[motion] look_effects` names it) and by metator (which windows
//!   each hook applies to).
//!
//! The person's choice per hook is `limen.toml`'s `[motion.effects]`
//! ([`Choice`]): the look's effect, or limen's own.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::schema::limen::Curve;
use crate::schema::rules::Pattern;

/// Every hook, by its name in `[effects]` and `[motion.effects]`
/// (limen-protocols' `effects::Hook::name`).
pub const HOOKS: [&str; 12] = [
    "open",
    "close",
    "resize",
    "minimize",
    "restore",
    "to_workspace",
    "focus",
    "workspace",
    "lock",
    "unlock",
    "move",
    "post",
];

/// The hooks that may deform the window (a vertex function, a grid).
pub const DEFORMING: [&str; 6] = ["open", "close", "minimize", "restore", "to_workspace", "move"];

/// The hooks of the whole desktop: their effect has no `windows`.
pub const DESKTOP: [&str; 3] = ["workspace", "lock", "unlock"];

/// The most numbers an effect is given.
pub const MAX_PARAMS: usize = 16;
/// The densest grid of a deformation, per side.
pub const MAX_GRID: u32 = 32;
/// The longest an effect may last, in milliseconds.
pub const MAX_DURATION: u32 = 1500;
/// The most window patterns of one effect.
pub const MAX_WINDOWS: usize = 32;

/// One number given to a shader: a literal, or `"option:KEY"`, the value
/// of the package's own option (a `number` or `slider`, a `toggle` as 0 or
/// 1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Param {
    Number(f64),
    Option(String),
}

/// Which windows an effect applies to: those a rule with these patterns
/// would match (`app_id`, `title`; at least one).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Windows {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app_id: Option<Pattern>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<Pattern>,
}

/// `[effects.HOOK]` of a look or a plugin.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Declared {
    /// A `.wgsl` file in the package, or `builtin:NAME`, one of limen's
    /// effects ([`BUILTIN`]).
    pub shader: String,
    /// Milliseconds, at most [`MAX_DURATION`]; the hook's own if unset.
    pub duration: Option<u32>,
    /// How the progress runs (a curve, or `"spring"`: `[motion]`'s).
    pub curve: Option<Curve>,
    #[serde(default)]
    pub params: Vec<Param>,
    /// The windows it applies to; every window when empty.
    #[serde(default)]
    pub windows: Vec<Windows>,
    /// A deformation's grid, cells per side (2 to [`MAX_GRID`]).
    pub grid: Option<u32>,
    /// `move`: the springs the grid follows the pointer with.
    pub stiffness: Option<f64>,
    pub damping: Option<f64>,
    /// `post`: the shader reads `anim.time` (frames are drawn while the
    /// window shows); without it time stays 0 and nothing is redrawn.
    #[serde(default)]
    pub animated: bool,
}

/// The effects limen ships, for `shader = "builtin:NAME"`: (name, hook).
/// Their WGSL is limen-protocols' `effects::library`.
pub const BUILTIN: [(&str, &str); 8] = [
    ("scale-fade-open", "open"),
    ("scale-fade-close", "close"),
    ("dissolve-close", "close"),
    ("genie-minimize", "minimize"),
    ("genie-restore", "restore"),
    ("glide", "workspace"),
    ("push", "workspace"),
    ("wobbly", "move"),
];

/// The prefix of a built-in effect's name.
pub const BUILTIN_PREFIX: &str = "builtin:";

impl Declared {
    /// Checks one declaration for `hook`; `inside` says whether a relative
    /// path stays inside the package (the caller's check), `options` which
    /// of the package's options may be named (key, numeric).
    pub fn check(
        &self,
        hook: &str,
        inside: &dyn Fn(&str) -> Result<(), String>,
        options: &dyn Fn(&str) -> Option<bool>,
    ) -> Result<(), String> {
        let at = format!("effects.{hook}");
        if !HOOKS.contains(&hook) {
            return Err(format!("{at}: no such hook; the hooks are {}", HOOKS.join(", ")));
        }
        if let Some(name) = self.shader.strip_prefix(BUILTIN_PREFIX) {
            match BUILTIN.iter().find(|(n, _)| *n == name) {
                None => {
                    return Err(format!(
                        "{at}.shader: no built-in effect \"{name}\"; they are {}",
                        BUILTIN.map(|(n, _)| n).join(", ")
                    ));
                }
                Some((_, h)) if *h != hook => {
                    return Err(format!("{at}.shader: \"{name}\" is an effect for {h}, not {hook}"));
                }
                _ => {}
            }
        } else {
            inside(&self.shader).map_err(|e| format!("{at}.shader: {e}"))?;
            if !self.shader.ends_with(".wgsl") {
                return Err(format!("{at}.shader: \"{}\" is not a .wgsl file", self.shader));
            }
        }
        if let Some(d) = self.duration
            && !(50..=MAX_DURATION).contains(&d)
        {
            return Err(format!(
                "{at}.duration must be between 50 and {MAX_DURATION} ms, found {d}"
            ));
        }
        if self.params.len() > MAX_PARAMS {
            return Err(format!(
                "{at}.params: at most {MAX_PARAMS} numbers, found {}",
                self.params.len()
            ));
        }
        for p in &self.params {
            match p {
                Param::Number(v) if !v.is_finite() => return Err(format!("{at}.params: {v} is not a number")),
                Param::Number(_) => {}
                Param::Option(o) => {
                    let Some(key) = o.strip_prefix("option:") else {
                        return Err(format!("{at}.params: \"{o}\" is neither a number nor \"option:KEY\""));
                    };
                    match options(key) {
                        None => return Err(format!("{at}.params: no option \"{key}\"")),
                        Some(false) => {
                            return Err(format!(
                                "{at}.params: option \"{key}\" is not a number, a slider or a toggle"
                            ));
                        }
                        Some(true) => {}
                    }
                }
            }
        }
        if !self.windows.is_empty() && DESKTOP.contains(&hook) {
            return Err(format!("{at}.windows: {hook} is the whole desktop's, not a window's"));
        }
        if self.windows.len() > MAX_WINDOWS {
            return Err(format!("{at}.windows: at most {MAX_WINDOWS}"));
        }
        if self.windows.iter().any(|w| w.app_id.is_none() && w.title.is_none()) {
            return Err(format!("{at}.windows: each needs an app_id or a title"));
        }
        if let Some(g) = self.grid {
            if !DEFORMING.contains(&hook) {
                return Err(format!("{at}.grid: {hook} does not deform windows"));
            }
            if !(2..=MAX_GRID).contains(&g) {
                return Err(format!("{at}.grid must be between 2 and {MAX_GRID}, found {g}"));
            }
        }
        if (self.stiffness.is_some() || self.damping.is_some()) && hook != "move" {
            return Err(format!("{at}: stiffness and damping are for move"));
        }
        if let Some(k) = self.stiffness
            && !(10.0..=5000.0).contains(&k)
        {
            return Err(format!("{at}.stiffness must be between 10 and 5000, found {k}"));
        }
        if let Some(d) = self.damping
            && !(0.05..=5.0).contains(&d)
        {
            return Err(format!("{at}.damping must be between 0.05 and 5, found {d}"));
        }
        if self.animated && hook != "post" {
            return Err(format!("{at}.animated is for post"));
        }
        Ok(())
    }

    /// The effect planned: the shader's absolute path (or its built-in
    /// name), the options' values (`options`: KEY → number) in place.
    pub fn plan(&self, dir: &Path, options: &dyn Fn(&str) -> Option<f64>) -> Planned {
        let shader = if self.shader.starts_with(BUILTIN_PREFIX) {
            PathBuf::from(&self.shader)
        } else {
            dir.join(&self.shader)
        };
        Planned {
            shader,
            duration: self.duration,
            curve: self.curve,
            params: self
                .params
                .iter()
                .map(|p| match p {
                    Param::Number(v) => *v,
                    Param::Option(o) => o.strip_prefix("option:").and_then(options).unwrap_or(0.0),
                })
                .collect(),
            windows: self.windows.clone(),
            grid: self.grid,
            stiffness: self.stiffness,
            damping: self.damping,
            animated: self.animated,
        }
    }
}

/// The plan of a look's effects (`[effects]` of `m`, a look installed in
/// `dir`), its options' numbers from `given` (`[look.options.ID]` of
/// victi.toml) or their defaults, and its palette: `[style.colors]` by
/// role, else the frame colours of `[style.palette]` that stand for one.
/// `None` for a look without effects.
pub fn look_plan(m: &crate::look::manifest::Manifest, dir: &Path, given: Option<&toml::Table>) -> Option<Plan> {
    if m.effects.is_empty() {
        return None;
    }
    let (values, _) = crate::options::values(&m.options, given);
    let option = |key: &str| values.get(key).and_then(number);
    let hooks = m
        .effects
        .iter()
        .map(|(hook, d)| (hook.clone(), d.plan(dir, &option)))
        .collect();
    let mut dark = BTreeMap::new();
    let mut light = BTreeMap::new();
    for role in PALETTE_ROLES {
        let frame = match role {
            "fg" => "text",
            "edge" => "border_active",
            "danger" => "urgent",
            other => other,
        };
        let Some(c) = m.style.colors.get(role).or_else(|| m.style.palette.get(frame)) else {
            continue;
        };
        if Plan::linear(c.dark()).is_some() && Plan::linear(c.light()).is_some() {
            dark.insert(role.to_owned(), c.dark().to_owned());
            light.insert(role.to_owned(), c.light().to_owned());
        }
    }
    Some(Plan {
        source: format!("look:{}", m.look.id),
        dark,
        light,
        hooks,
    })
}

/// A plugin's effects for [`with_plugins`]: its id, its `[effects]`, its
/// folder, its options' values.
pub type PluginEffects<'a> = (
    String,
    &'a BTreeMap<String, Declared>,
    &'a Path,
    BTreeMap<String, toml::Value>,
);

/// `plan` (a look's, or none) with the effects of plugins granted
/// `window_effects` (each: its id, its `[effects]`, its folder, its options'
/// values): a hook the look has no effect for takes the first plugin's that
/// has one. `None` when nobody gives any.
pub fn with_plugins(plan: Option<Plan>, plugins: &[PluginEffects<'_>]) -> Option<Plan> {
    let mut out = plan.unwrap_or_default();
    for (id, effects, dir, values) in plugins {
        let option = |key: &str| values.get(key).and_then(number);
        let mut used = false;
        for (hook, d) in effects.iter() {
            if !out.hooks.contains_key(hook) {
                out.hooks.insert(hook.clone(), d.plan(dir, &option));
                used = true;
            }
        }
        if used {
            out.source = if out.source.is_empty() {
                format!("plugin:{id}")
            } else {
                format!("{}, plugin:{id}", out.source)
            };
        }
    }
    (!out.hooks.is_empty()).then_some(out)
}

impl Plan {
    /// A file name of its own for this plan: its text's hash, so that a
    /// changed plan is a new file and the compositor reads it again.
    pub fn file_name(&self) -> String {
        use sha2::{Digest, Sha256};
        let hash = Sha256::digest(self.to_text().as_bytes());
        let hex: String = hash.iter().take(8).map(|b| format!("{b:02x}")).collect();
        format!("{hex}.toml")
    }
}

/// Whether an option of this kind gives a number (`number`, `slider`, a
/// `toggle` as 0 or 1).
pub fn numeric(kind: crate::options::OptionKind) -> bool {
    use crate::options::OptionKind as K;
    matches!(kind, K::Number | K::Slider | K::Toggle)
}

/// An option's value as a shader's number.
pub fn number(v: &toml::Value) -> Option<f64> {
    match v {
        toml::Value::Float(f) => Some(*f),
        toml::Value::Integer(i) => Some(*i as f64),
        toml::Value::Boolean(b) => Some(f64::from(u8::from(*b))),
        _ => None,
    }
}

/// Checks a package's `[effects]`.
pub fn check_all(
    effects: &BTreeMap<String, Declared>,
    inside: &dyn Fn(&str) -> Result<(), String>,
    options: &dyn Fn(&str) -> Option<bool>,
) -> Result<(), String> {
    for (hook, d) in effects {
        d.check(hook, inside, options)?;
    }
    Ok(())
}

/// One effect of a [`Plan`].
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Planned {
    /// An absolute path, or `builtin:NAME`.
    pub shader: PathBuf,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub curve: Option<Curve>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<f64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub windows: Vec<Windows>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grid: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stiffness: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub damping: Option<f64>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub animated: bool,
}

impl Planned {
    /// The built-in effect it names, if it names one.
    pub fn builtin(&self) -> Option<&str> {
        self.shader.to_str()?.strip_prefix(BUILTIN_PREFIX)
    }
}

/// The palette roles a shader is given (`anim.palette`), as `#rrggbb` or
/// `#rrggbbaa`, per scheme.
pub const PALETTE_ROLES: [&str; 8] = ["accent", "fg", "bg", "surface", "edge", "danger", "warning", "success"];

/// The effects in use, as the shell resolved them for the compositor.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Plan {
    /// Who gives them: `look:ID` or `plugin:ID`, for messages.
    pub source: String,
    /// Role → colour, dark scheme.
    pub dark: BTreeMap<String, String>,
    /// Role → colour, light scheme.
    pub light: BTreeMap<String, String>,
    /// Hook → effect.
    pub hooks: BTreeMap<String, Planned>,
}

impl Plan {
    /// Reads and checks a plan's text.
    pub fn parse(text: &str) -> Result<Plan, String> {
        let plan: Plan = toml::from_str(text).map_err(|e| e.message().to_owned())?;
        for (hook, p) in &plan.hooks {
            if !HOOKS.contains(&hook.as_str()) {
                return Err(format!("hooks.{hook}: no such hook"));
            }
            if p.params.len() > MAX_PARAMS || p.params.iter().any(|v| !v.is_finite()) {
                return Err(format!("hooks.{hook}.params: at most {MAX_PARAMS} finite numbers"));
            }
            if p.duration.is_some_and(|d| !(50..=MAX_DURATION).contains(&d)) {
                return Err(format!("hooks.{hook}.duration: 50 to {MAX_DURATION} ms"));
            }
            if p.grid.is_some_and(|g| !(2..=MAX_GRID).contains(&g)) {
                return Err(format!("hooks.{hook}.grid: 2 to {MAX_GRID}"));
            }
            if p.builtin().is_none() && !p.shader.is_absolute() {
                return Err(format!("hooks.{hook}.shader: an absolute path or builtin:NAME"));
            }
        }
        Ok(plan)
    }

    pub fn to_text(&self) -> String {
        toml::to_string(self).unwrap_or_default()
    }

    /// A `#rrggbb[aa]` colour as linear, premultiplied RGBA (how a shader
    /// receives it).
    pub fn linear(hex: &str) -> Option<[f32; 4]> {
        let h = hex.strip_prefix('#')?;
        let byte = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok();
        let (r, g, b) = (byte(0)?, byte(2)?, byte(4)?);
        let a = match h.len() {
            6 => 255,
            8 => byte(6)?,
            _ => return None,
        };
        let lin = |c: u8| {
            let c = f32::from(c) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        let a = f32::from(a) / 255.0;
        Some([lin(r) * a, lin(g) * a, lin(b) * a, a])
    }
}

/// `[motion.effects]` of limen.toml: per hook, where its effect comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Choice {
    /// The look's effect for it, when the look (or a plugin) has one;
    /// limen's own otherwise.
    #[default]
    Look,
    /// limen's own: no effect (open, close, minimize, restore, to_workspace,
    /// focus, lock, move, post), the stretched picture (resize), the fade
    /// (unlock).
    Builtin,
}

impl Choice {
    pub fn name(self) -> &'static str {
        match self {
            Choice::Look => "look",
            Choice::Builtin => "builtin",
        }
    }
}

/// `[motion.effects]`: one [`Choice`] per hook (the workspace switch's is
/// `[motion] workspace = "look"`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Choices {
    pub open: Choice,
    pub close: Choice,
    pub resize: Choice,
    pub minimize: Choice,
    pub restore: Choice,
    pub to_workspace: Choice,
    pub focus: Choice,
    pub lock: Choice,
    pub unlock: Choice,
    #[serde(rename = "move")]
    pub move_: Choice,
    pub post: Choice,
}

impl Choices {
    /// The choice for `hook` (`workspace` has none here: always look).
    pub fn get(&self, hook: &str) -> Choice {
        match hook {
            "open" => self.open,
            "close" => self.close,
            "resize" => self.resize,
            "minimize" => self.minimize,
            "restore" => self.restore,
            "to_workspace" => self.to_workspace,
            "focus" => self.focus,
            "lock" => self.lock,
            "unlock" => self.unlock,
            "move" => self.move_,
            "post" => self.post,
            _ => Choice::Look,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inside(p: &str) -> Result<(), String> {
        if p.contains("..") {
            Err("outside the look".into())
        } else {
            Ok(())
        }
    }

    fn options(k: &str) -> Option<bool> {
        match k {
            "speed" => Some(true),
            "label" => Some(false),
            _ => None,
        }
    }

    fn declared(text: &str) -> BTreeMap<String, Declared> {
        toml::from_str(text).unwrap()
    }

    #[test]
    fn a_good_declaration_is_planned() {
        let e = declared(
            "[open]\nshader = \"fx/open.wgsl\"\nduration = 300\ncurve = \"ease-out\"\nparams = [0.9, \"option:speed\"]\nwindows = [{ app_id = \"org.example.*\" }]\n[workspace]\nshader = \"builtin:glide\"\n",
        );
        check_all(&e, &inside, &options).unwrap();
        let p = e["open"].plan(Path::new("/looks/x"), &|k| (k == "speed").then_some(2.5));
        assert_eq!(p.shader, PathBuf::from("/looks/x/fx/open.wgsl"));
        assert_eq!(p.params, vec![0.9, 2.5]);
        assert_eq!(e["workspace"].plan(Path::new("/x"), &|_| None).builtin(), Some("glide"));
        let plan = Plan {
            source: "look:x".into(),
            hooks: BTreeMap::from([("open".into(), p)]),
            ..Default::default()
        };
        assert_eq!(Plan::parse(&plan.to_text()).unwrap(), plan);
    }

    #[test]
    fn each_refusal_says_why() {
        for (text, why) in [
            ("[opening]\nshader = \"a.wgsl\"", "no such hook"),
            ("[open]\nshader = \"../a.wgsl\"", "outside"),
            ("[open]\nshader = \"a.glsl\"", "not a .wgsl"),
            ("[open]\nshader = \"builtin:nope\"", "no built-in"),
            ("[open]\nshader = \"builtin:glide\"", "for workspace"),
            ("[open]\nshader = \"a.wgsl\"\nduration = 5000", "between 50 and 1500"),
            ("[open]\nshader = \"a.wgsl\"\nparams = [\"option:nope\"]", "no option"),
            (
                "[open]\nshader = \"a.wgsl\"\nparams = [\"option:label\"]",
                "not a number",
            ),
            ("[open]\nshader = \"a.wgsl\"\nparams = [\"x\"]", "neither"),
            (
                "[workspace]\nshader = \"a.wgsl\"\nwindows = [{ app_id = \"x\" }]",
                "whole desktop",
            ),
            ("[open]\nshader = \"a.wgsl\"\nwindows = [{}]", "app_id or a title"),
            ("[focus]\nshader = \"a.wgsl\"\ngrid = 8", "does not deform"),
            ("[move]\nshader = \"a.wgsl\"\ngrid = 64", "between 2 and 32"),
            ("[open]\nshader = \"a.wgsl\"\nstiffness = 100.0", "for move"),
            ("[open]\nshader = \"a.wgsl\"\nanimated = true", "for post"),
        ] {
            let e = check_all(&declared(text), &inside, &options).unwrap_err();
            assert!(e.contains(why), "{text}: {e}");
        }
        let many = format!("[open]\nshader = \"a.wgsl\"\nparams = [{}]", vec!["1.0"; 17].join(", "));
        assert!(
            check_all(&declared(&many), &inside, &options)
                .unwrap_err()
                .contains("at most 16")
        );
    }

    #[test]
    fn a_plan_is_checked_when_read() {
        assert!(Plan::parse("[hooks.open]\nshader = \"relative.wgsl\"").is_err());
        assert!(Plan::parse("[hooks.nope]\nshader = \"/a.wgsl\"").is_err());
        assert!(Plan::parse("[hooks.open]\nshader = \"/a.wgsl\"\nduration = 9000").is_err());
        assert!(Plan::parse("[hooks.open]\nshader = \"builtin:scale-fade-open\"").is_ok());
    }

    #[test]
    fn colours_are_linear_and_premultiplied() {
        assert_eq!(Plan::linear("#ffffff"), Some([1.0, 1.0, 1.0, 1.0]));
        assert_eq!(Plan::linear("#00000000"), Some([0.0; 4]));
        let [r, _, _, a] = Plan::linear("#ff000080").unwrap();
        assert!((a - 128.0 / 255.0).abs() < 1e-6 && (r - a).abs() < 1e-6);
        assert_eq!(Plan::linear("red"), None);
    }

    #[test]
    fn a_look_s_plan_has_its_options_and_palette() {
        let m = crate::look::manifest::Manifest::parse(
            "[look]\nid = \"x\"\nname = \"X\"\nversion = \"1.0.0\"\nauthor = \"A\"\nkind = \"style\"\n\
             [style.palette]\nborder_active = { dark = \"#7aa2f7\", light = \"#2f5fd0\" }\n\
             [options.speed]\nkind = \"slider\"\nlabel = \"Speed\"\nmin = 1\nmax = 4\nstep = 1\ndefault = 2\n\
             [effects.open]\nshader = \"fx/open.wgsl\"\nparams = [\"option:speed\", 0.5]\n",
        )
        .unwrap();
        let plan = look_plan(&m, Path::new("/looks/x"), None).unwrap();
        assert_eq!(plan.source, "look:x");
        assert_eq!(plan.hooks["open"].params, vec![2.0, 0.5]);
        assert_eq!(plan.dark["edge"], "#7aa2f7");
        assert_eq!(plan.light["edge"], "#2f5fd0");
        let given: toml::Table = toml::from_str("speed = 3").unwrap();
        let other = look_plan(&m, Path::new("/looks/x"), Some(&given)).unwrap();
        assert_eq!(other.hooks["open"].params[0], 3.0);
        assert_ne!(plan.file_name(), other.file_name(), "a changed plan is another file");
        assert_eq!(
            plan.file_name(),
            look_plan(&m, Path::new("/looks/x"), None).unwrap().file_name()
        );
        let mut plain = m.clone();
        plain.effects.clear();
        assert!(look_plan(&plain, Path::new("/looks/x"), None).is_none());
    }

    #[test]
    fn plugins_fill_the_hooks_a_look_leaves() {
        let look = Plan {
            source: "look:x".into(),
            hooks: BTreeMap::from([(
                "close".to_owned(),
                declared("[c]\nshader = \"builtin:dissolve-close\"\n")["c"].plan(Path::new("/l"), &|_| None),
            )]),
            ..Default::default()
        };
        let fx = declared("[close]\nshader = \"a.wgsl\"\n[open]\nshader = \"o.wgsl\"\nparams = [\"option:speed\"]\n");
        let values = BTreeMap::from([("speed".to_owned(), toml::Value::Integer(3))]);
        let plan = with_plugins(Some(look), &[("p".into(), &fx, Path::new("/plugins/p"), values)]).unwrap();
        assert_eq!(
            plan.hooks["close"].builtin(),
            Some("dissolve-close"),
            "the look's stays"
        );
        assert_eq!(plan.hooks["open"].shader, PathBuf::from("/plugins/p/o.wgsl"));
        assert_eq!(plan.hooks["open"].params, vec![3.0]);
        assert_eq!(plan.source, "look:x, plugin:p");
        assert!(with_plugins(None, &[]).is_none());
    }

    #[test]
    fn every_hook_has_a_choice_but_the_switch() {
        let c: Choices = toml::from_str("open = \"builtin\"\nmove = \"builtin\"").unwrap();
        assert_eq!(c.get("open"), Choice::Builtin);
        assert_eq!(c.get("move"), Choice::Builtin);
        assert_eq!(c.get("close"), Choice::Look);
        assert!(toml::from_str::<Choices>("workspace = \"look\"").is_err());
    }
}
