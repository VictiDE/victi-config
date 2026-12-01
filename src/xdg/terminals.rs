//! The default terminal, as the proposed xdg-terminal-exec specification
//! finds it, and `xdg-terminals.list` changed to make one the default.
//!
//! The lists, most important first: in `$XDG_CONFIG_HOME`, then each of
//! `$XDG_CONFIG_DIRS`, then `xdg-terminal-exec/` of `$XDG_DATA_HOME` and of
//! each of `$XDG_DATA_DIRS`: `$desktop-xdg-terminals.list` for each name of
//! `XDG_CURRENT_DESKTOP` (lowercased, in its order), then
//! `xdg-terminals.list`. A line is a desktop id (`foot.desktop`), or one of
//! its actions (`foot.desktop:server`), in order of preference; `-ID`
//! leaves an entry out of the fallback, `+ID` keeps it in; `#` starts a
//! comment; a line starting with `/` is a directive of one implementation
//! or another, and is passed over here.
//!
//! **The terminal**: the first entry the lists name that is installed and
//! in the `TerminalEmulator` category (whatever its `OnlyShowIn` says).
//! With none, the fallback: the installed `TerminalEmulator` entries this
//! desktop shows, those left out apart; foot first (VictiDE's terminal
//! before there was a choice), then in the order of the applications
//! folders and by id.
//!
//! **Its command**: the entry's `Exec` (or its action's) without field
//! codes, then, for a command to run in it, `X-TerminalArgExec` (`-e` when
//! the entry does not say; nothing when it says it is empty), then the
//! command's words, unchanged.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::{Applications, Dirs, Entry};

/// A line of a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    /// An entry by its id, and maybe one of its actions.
    Entry(String, Option<String>),
    /// `-ID`: never chosen by the fallback.
    Exclude(String),
    /// `+ID`: kept for the fallback (nothing to do here).
    Protect(String),
    /// A comment, a blank line, a directive.
    Other,
}

pub fn parse_line(line: &str) -> Line {
    let l = line.trim();
    if l.is_empty() || l.starts_with('#') || l.starts_with('/') {
        return Line::Other;
    }
    if let Some(id) = l.strip_prefix('-') {
        return Line::Exclude(super::desktop_id(id));
    }
    if let Some(id) = l.strip_prefix('+') {
        return Line::Protect(super::desktop_id(id));
    }
    if !l.contains(".desktop") {
        return Line::Other;
    }
    match l.split_once(".desktop:") {
        Some((id, action)) => Line::Entry(
            format!("{id}.desktop"),
            Some(action.trim().to_owned()).filter(|a| !a.is_empty()),
        ),
        None => Line::Entry(super::desktop_id(l), None),
    }
}

/// The lists, most important first (those that are not there included).
pub fn list_files(dirs: &Dirs) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut add = |dir: &Path| {
        for d in &dirs.desktops {
            out.push(dir.join(format!("{d}-xdg-terminals.list")));
        }
        out.push(dir.join("xdg-terminals.list"));
    };
    for d in std::iter::once(&dirs.config_home).chain(&dirs.config_dirs) {
        add(d);
    }
    for d in std::iter::once(&dirs.data_home).chain(&dirs.data_dirs) {
        add(&d.join("xdg-terminal-exec"));
    }
    out
}

/// The terminal chosen, and how to run it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Terminal {
    /// Its desktop id (`foot.desktop`).
    pub id: String,
    /// The action named after the id in a list (`server`), if any.
    pub action: Option<String>,
    /// Its `Exec` (or its action's), as words, field codes taken out.
    pub words: Vec<String>,
    /// What goes before a command run in it (`-e`; `""`: nothing).
    pub exec_arg: String,
    /// Named by a list (`false`: the fallback chose it).
    pub listed: bool,
}

impl Terminal {
    /// The words that open it, running `command` in it when there is one.
    pub fn command(&self, command: &[String]) -> Vec<String> {
        let mut out = self.words.clone();
        if !command.is_empty() {
            if !self.exec_arg.is_empty() {
                out.push(self.exec_arg.clone());
            }
            out.extend(command.iter().cloned());
        }
        out
    }
}

/// Whether an entry can be the terminal.
pub fn is_terminal(e: &Entry) -> bool {
    e.installed() && e.has_category("TerminalEmulator")
}

/// The terminals a person may choose from: the installed
/// `TerminalEmulator` entries this desktop shows, by name.
pub fn candidates<'a>(apps: &'a Applications, desktops: &[String]) -> Vec<&'a Entry> {
    let mut out: Vec<&Entry> = apps.iter().filter(|e| is_terminal(e) && e.shown(desktops)).collect();
    out.sort_by_cached_key(|e| (e.name.to_lowercase(), e.id.clone()));
    out
}

/// An entry a list names: its id, the action, the list.
type Named = (String, Option<String>, PathBuf);

/// What the lists say, most important first: the entries named, and those
/// left out of the fallback.
fn read_lists(dirs: &Dirs) -> (Vec<Named>, HashSet<String>) {
    let mut named = Vec::new();
    let mut excluded = HashSet::new();
    for path in list_files(dirs) {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        for line in text.lines() {
            match parse_line(line) {
                Line::Entry(id, action) => {
                    if !named.iter().any(|(i, a, _)| *i == id && *a == action) {
                        named.push((id, action, path.clone()));
                    }
                }
                Line::Exclude(id) => {
                    excluded.insert(id);
                }
                Line::Protect(_) | Line::Other => {}
            }
        }
    }
    (named, excluded)
}

/// The first entry the lists name, installed or not, and the list; `None`
/// when no list names one. When it is not [`resolve`]'s, the terminal
/// chosen is gone.
pub fn named_first(dirs: &Dirs) -> Option<(String, PathBuf)> {
    read_lists(dirs).0.into_iter().next().map(|(id, _, p)| (id, p))
}

/// The terminal, as the specification chooses it.
pub fn resolve(dirs: &Dirs, apps: &Applications) -> Option<Terminal> {
    let (named, excluded) = read_lists(dirs);
    let make = |e: &Entry, action: Option<&String>, listed: bool| -> Option<Terminal> {
        let exec = match action {
            Some(a) => &e.actions.iter().find(|(n, _)| n == a)?.1,
            None => &e.exec,
        };
        let words: Vec<String> = super::exec::expand(e, exec, &[]).ok()?;
        Some(Terminal {
            id: e.id.clone(),
            action: action.cloned(),
            words,
            exec_arg: e.terminal_arg_exec.clone().unwrap_or_else(|| "-e".into()),
            listed,
        })
    };
    for (id, action, _) in &named {
        if let Some(t) = apps
            .get(id)
            .filter(|e| is_terminal(e))
            .and_then(|e| make(e, action.as_ref(), true))
        {
            return Some(t);
        }
    }
    let mut fallback: Vec<&Entry> = apps
        .iter()
        .filter(|e| is_terminal(e) && e.shown(&dirs.desktops) && !excluded.contains(&e.id))
        .collect();
    fallback.sort_by_key(|e| (e.id != "foot.desktop", e.dir, e.id.clone()));
    fallback.into_iter().find_map(|e| make(e, None, false))
}

/// `text` (an `xdg-terminals.list`; "" when there is none) with `id` its
/// first entry: put before the first entry line (or at the end when there
/// is none), and taken out where it was named without an action. Comments,
/// directives, other entries and their order are kept.
pub fn with_first(text: &str, id: &str) -> String {
    let id = super::desktop_id(id);
    let mut lines: Vec<String> = text
        .lines()
        .filter(|l| parse_line(l) != Line::Entry(id.clone(), None))
        .map(str::to_owned)
        .collect();
    let at = lines
        .iter()
        .position(|l| matches!(parse_line(l), Line::Entry(..)))
        .unwrap_or(lines.len());
    lines.insert(at, id);
    let mut s = lines.join("\n");
    s.push('\n');
    s
}

#[cfg(test)]
mod tests {
    use super::super::tests::{app, write};
    use super::super::{Locale, desktops};
    use super::*;

    fn tree() -> (tempfile::TempDir, Dirs) {
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        let dirs = Dirs {
            config_home: p.join("home/.config"),
            config_dirs: vec![p.join("etc/xdg")],
            data_home: p.join("home/.local/share"),
            data_dirs: vec![p.join("usr/share")],
            desktops: desktops("victi:X-victi"),
        };
        let apps = dirs.data_dirs[0].join("applications");
        write(
            &apps,
            "foot.desktop",
            &app(
                "Foot",
                "Categories=System;TerminalEmulator;\nActions=server;\n[Desktop Action server]\nName=Server\nExec=foot --server\n",
            ),
        );
        write(
            &apps,
            "kitty.desktop",
            &app("Kitty", "Categories=System;TerminalEmulator;\nX-TerminalArgExec=--\n"),
        );
        write(
            &apps,
            "alacritty.desktop",
            "[Desktop Entry]\nType=Application\nName=Alacritty\nExec=alacritty %F\nCategories=TerminalEmulator;\n",
        );
        write(
            &apps,
            "gterm.desktop",
            &app(
                "GTerm",
                "Categories=TerminalEmulator;\nOnlyShowIn=GNOME;\nX-TerminalArgExec=\n",
            ),
        );
        write(&apps, "editor.desktop", &app("Editor", "Categories=Utility;\n"));
        (d, dirs)
    }

    fn apps(dirs: &Dirs) -> Applications {
        Applications::scan(dirs.applications(), &Locale::default(), &|_| true)
    }

    #[test]
    fn a_list_line_is_an_entry_an_action_or_nothing() {
        assert_eq!(parse_line("foot.desktop"), Line::Entry("foot.desktop".into(), None));
        assert_eq!(
            parse_line(" foot.desktop:server "),
            Line::Entry("foot.desktop".into(), Some("server".into()))
        );
        assert_eq!(parse_line("-xterm.desktop"), Line::Exclude("xterm.desktop".into()));
        assert_eq!(parse_line("+kitty.desktop"), Line::Protect("kitty.desktop".into()));
        assert_eq!(parse_line("# foot.desktop"), Line::Other);
        assert_eq!(parse_line("/execarg_default:foot.desktop:-e"), Line::Other);
        assert_eq!(parse_line("nonsense"), Line::Other);
    }

    #[test]
    fn the_lists_are_read_in_their_order_and_the_fallback_prefers_foot() {
        let (_d, dirs) = tree();
        let a = apps(&dirs);
        // Nothing listed: foot, as before there was a choice.
        let t = resolve(&dirs, &a).unwrap();
        assert_eq!((t.id.as_str(), t.listed), ("foot.desktop", false));
        assert_eq!(t.command(&[]), ["foot"]);
        assert_eq!(t.command(&["btop".into()]), ["foot", "-e", "btop"]);
        // Left out of the fallback: the next by folder and id (gterm is
        // not shown in this desktop).
        write(&dirs.config_home, "xdg-terminals.list", "-foot.desktop\n");
        assert_eq!(resolve(&dirs, &apps(&dirs)).unwrap().id, "alacritty.desktop");
        // The distribution's list, the administrator's, the user's, the
        // user's for this desktop: each over the last.
        write(
            &dirs.data_dirs[0].join("xdg-terminal-exec"),
            "xdg-terminals.list",
            "kitty.desktop\n",
        );
        assert_eq!(resolve(&dirs, &a).unwrap().id, "kitty.desktop");
        write(&dirs.config_dirs[0], "xdg-terminals.list", "alacritty.desktop\n");
        assert_eq!(resolve(&dirs, &a).unwrap().id, "alacritty.desktop");
        write(
            &dirs.config_home,
            "xdg-terminals.list",
            "# mine\n/execarg_compat\ngone.desktop\neditor.desktop\nkitty.desktop\n",
        );
        let t = resolve(&dirs, &a).unwrap();
        assert_eq!(
            (t.id.as_str(), t.listed),
            ("kitty.desktop", true),
            "gone and not a terminal: passed over"
        );
        assert_eq!(t.command(&["btop".into(), "-x".into()]), ["kitty", "--", "btop", "-x"]);
        assert_eq!(named_first(&dirs).unwrap().0, "gone.desktop");
        write(&dirs.config_home, "x-victi-xdg-terminals.list", "foot.desktop:server\n");
        let t = resolve(&dirs, &a).unwrap();
        assert_eq!((t.id.as_str(), t.action.as_deref()), ("foot.desktop", Some("server")));
        assert_eq!(t.command(&[]), ["foot", "--server"]);
        write(&dirs.config_home, "victi-xdg-terminals.list", "gterm.desktop\n");
        let t = resolve(&dirs, &a).unwrap();
        assert_eq!(t.id, "gterm.desktop", "named: OnlyShowIn does not count");
        assert_eq!(
            t.command(&["top".into()]),
            ["gterm", "top"],
            "an empty X-TerminalArgExec"
        );
        // Field codes are taken out.
        write(&dirs.config_home, "victi-xdg-terminals.list", "alacritty.desktop\n");
        assert_eq!(resolve(&dirs, &a).unwrap().command(&[]), ["alacritty"]);
    }

    #[test]
    fn the_candidates_are_the_terminals_this_desktop_shows() {
        let (_d, dirs) = tree();
        let a = apps(&dirs);
        let ids: Vec<&str> = candidates(&a, &dirs.desktops).iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["alacritty.desktop", "foot.desktop", "kitty.desktop"]);
        // No terminal at all.
        let empty = Applications::default();
        assert!(candidates(&empty, &dirs.desktops).is_empty());
        assert_eq!(resolve(&dirs, &empty), None);
    }

    #[test]
    fn a_terminal_is_put_first_keeping_the_rest() {
        assert_eq!(with_first("", "kitty.desktop"), "kitty.desktop\n");
        assert_eq!(
            with_first(
                "# my terminals\n/execarg_compat\nfoot.desktop\n-xterm.desktop\nkitty.desktop\nkitty.desktop:quick\n",
                "kitty"
            ),
            "# my terminals\n/execarg_compat\nkitty.desktop\nfoot.desktop\n-xterm.desktop\nkitty.desktop:quick\n"
        );
        assert_eq!(
            with_first("# only a comment", "foot.desktop"),
            "# only a comment\nfoot.desktop\n"
        );
    }
}
