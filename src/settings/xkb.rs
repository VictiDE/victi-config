//! The xkb registry as `evdev.lst` lists it: keyboard models, layouts,
//! variants (per layout) and options (by group, such as `grp`, the keys
//! that switch layouts). What the keyboard layouts are chosen from, in
//! VictiDE's Settings and through the settings interface.

use std::collections::BTreeMap;
use std::path::Path;

/// Where the registry usually is.
pub const RULES: &str = "/usr/share/X11/xkb/rules/evdev.lst";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Registry {
    /// (name, description), in the file's order.
    pub models: Vec<(String, String)>,
    pub layouts: Vec<(String, String)>,
    /// layout → (variant, description).
    pub variants: BTreeMap<String, Vec<(String, String)>>,
    /// group (`grp`, `ctrl`, `compose`…) → (option, description).
    pub options: BTreeMap<String, Vec<(String, String)>>,
    /// group → what it is about.
    pub groups: BTreeMap<String, String>,
}

impl Registry {
    pub fn load(path: &Path) -> Registry {
        std::fs::read_to_string(path)
            .map(|t| Registry::parse(&t))
            .unwrap_or_default()
    }

    pub fn parse(text: &str) -> Registry {
        let mut r = Registry::default();
        let mut section = "";
        for line in text.lines() {
            if let Some(s) = line.strip_prefix('!') {
                section = match s.trim() {
                    "model" => "model",
                    "layout" => "layout",
                    "variant" => "variant",
                    "option" => "option",
                    _ => "",
                };
                continue;
            }
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let (name, desc) = match line.split_once(char::is_whitespace) {
                Some((n, d)) => (n.to_owned(), d.trim().to_owned()),
                None => (line.to_owned(), String::new()),
            };
            match section {
                "model" => r.models.push((name, desc)),
                "layout" => r.layouts.push((name, desc)),
                "variant" => {
                    if let Some((layout, d)) = desc.split_once(':') {
                        r.variants
                            .entry(layout.trim().to_owned())
                            .or_default()
                            .push((name, d.trim().to_owned()));
                    }
                }
                "option" => match name.split_once(':') {
                    Some((group, _)) => r.options.entry(group.to_owned()).or_default().push((name, desc)),
                    None => {
                        r.groups.insert(name, desc);
                    }
                },
                _ => {}
            }
        }
        r
    }

    /// The description of a layout, or its name.
    pub fn layout_name(&self, layout: &str) -> String {
        self.layouts
            .iter()
            .find(|(n, _)| n == layout)
            .map_or_else(|| layout.to_owned(), |(_, d)| d.clone())
    }

    pub fn variant_name(&self, layout: &str, variant: &str) -> String {
        if variant.is_empty() {
            return String::new();
        }
        self.variants
            .get(layout)
            .and_then(|v| v.iter().find(|(n, _)| n == variant))
            .map_or_else(|| variant.to_owned(), |(_, d)| d.clone())
    }

    pub fn option_name(&self, option: &str) -> String {
        self.options
            .values()
            .flatten()
            .find(|(n, _)| n == option)
            .map_or_else(|| option.to_owned(), |(_, d)| d.clone())
    }
}

/// The layouts and their variants of `[input.keyboard]`: two comma lists
/// that go together (`layout = "us,de"`, `variant = ",nodeadkeys"`).
pub fn pairs(layout: &str, variant: &str) -> Vec<(String, String)> {
    let vs: Vec<&str> = variant.split(',').collect();
    layout
        .split(',')
        .filter(|l| !l.trim().is_empty())
        .enumerate()
        .map(|(i, l)| (l.trim().to_owned(), vs.get(i).map_or("", |v| v.trim()).to_owned()))
        .collect()
}

/// The two lists back from pairs; the variant list is empty when every
/// variant is.
pub fn unpair(p: &[(String, String)]) -> (String, String) {
    let layout = p.iter().map(|(l, _)| l.as_str()).collect::<Vec<_>>().join(",");
    let variant = if p.iter().all(|(_, v)| v.is_empty()) {
        String::new()
    } else {
        p.iter().map(|(_, v)| v.as_str()).collect::<Vec<_>>().join(",")
    };
    (layout, variant)
}

/// The options list with every option of `group` taken out, and `with`
/// (if any) put in.
pub fn replace_group(options: &str, group: &str, with: Option<&str>) -> String {
    let prefix = format!("{group}:");
    let mut out: Vec<&str> = options
        .split(',')
        .map(str::trim)
        .filter(|o| !o.is_empty() && !o.starts_with(&prefix))
        .collect();
    if let Some(w) = with {
        out.push(w);
    }
    out.join(",")
}

/// The option of `group` in the list, if there is one.
pub fn option_of(options: &str, group: &str) -> Option<String> {
    let prefix = format!("{group}:");
    options
        .split(',')
        .map(str::trim)
        .find(|o| o.starts_with(&prefix))
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LST: &str = "! model\n  pc105           Generic 105-key PC\n\n! layout\n  us              English (US)\n  de              German\n\n! variant\n  intl            us: English (US, intl., with dead keys)\n  nodeadkeys      de: German (no dead keys)\n\n! option\n  grp                  Switching to another layout\n  grp:alt_shift_toggle Alt+Shift\n  ctrl                 Position of Ctrl\n  ctrl:nocaps          Caps Lock as Ctrl\n";

    #[test]
    fn reads_the_registry() {
        let r = Registry::parse(LST);
        assert_eq!(r.models, vec![("pc105".into(), "Generic 105-key PC".into())]);
        assert_eq!(r.layout_name("de"), "German");
        assert_eq!(r.variant_name("us", "intl"), "English (US, intl., with dead keys)");
        assert_eq!(
            r.options["grp"],
            vec![("grp:alt_shift_toggle".into(), "Alt+Shift".into())]
        );
        assert_eq!(r.groups["ctrl"], "Position of Ctrl");
        assert_eq!(r.option_name("ctrl:nocaps"), "Caps Lock as Ctrl");
    }

    #[test]
    fn the_real_registry_if_there_is_one() {
        let r = Registry::load(Path::new(RULES));
        if r.layouts.is_empty() {
            return;
        }
        assert!(r.layouts.len() > 50);
        assert!(
            r.variants
                .get("de")
                .is_some_and(|v| v.iter().any(|(n, _)| n == "nodeadkeys"))
        );
        assert!(r.options.get("grp").is_some_and(|v| v.len() > 10));
    }

    #[test]
    fn layouts_and_variants_go_together() {
        let p = pairs("us,de", ",nodeadkeys");
        assert_eq!(p, vec![("us".into(), "".into()), ("de".into(), "nodeadkeys".into())]);
        assert_eq!(unpair(&p), ("us,de".into(), ",nodeadkeys".into()));
        assert_eq!(unpair(&pairs("us", "")), ("us".into(), "".into()));
        assert_eq!(pairs("fr", "").len(), 1);
    }

    #[test]
    fn options_by_group() {
        let o = "ctrl:nocaps,grp:alt_shift_toggle,compose:ralt";
        assert_eq!(option_of(o, "grp").as_deref(), Some("grp:alt_shift_toggle"));
        assert_eq!(
            replace_group(o, "grp", Some("grp:win_space_toggle")),
            "ctrl:nocaps,compose:ralt,grp:win_space_toggle"
        );
        assert_eq!(replace_group(o, "grp", None), "ctrl:nocaps,compose:ralt");
        assert_eq!(replace_group("", "grp", None), "");
    }
}
