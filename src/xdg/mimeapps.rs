//! The default application of a type, as the MIME Applications
//! Associations Specification finds it, and `mimeapps.list` changed to make
//! one the default.
//!
//! The files, most important first ("level" by level):
//!
//! 1. `$XDG_CONFIG_HOME/$desktop-mimeapps.list`, `$XDG_CONFIG_HOME/mimeapps.list`
//! 2. each of `$XDG_CONFIG_DIRS`: `$desktop-mimeapps.list`, `mimeapps.list`
//! 3. `$XDG_DATA_HOME/applications/`: the same two (deprecated), and the
//!    desktop entries of that folder
//! 4. each of `$XDG_DATA_DIRS`'s `applications/`: the same two,
//!    `defaults.list` (older still, read as GLib and xdg-utils read it), and
//!    the desktop entries of that folder, in the order of its
//!    `mimeinfo.cache`
//!
//! `$desktop` is each name of `XDG_CURRENT_DESKTOP`, lowercased, in its
//! order. A desktop-specific file only says defaults; `[Added
//! Associations]` and `[Removed Associations]` are read from files named
//! `mimeapps.list` only.
//!
//! **Associations** of a type: level by level, the applications a file adds
//! (unless an earlier level removed them), then those it removes are
//! remembered as removed, then the entries of the level's folder that list
//! the type in `MimeType=`.
//!
//! **The default**: level by level and file by file, the first of its
//! `[Default Applications]` list that is installed; with none anywhere, the
//! first association. A default that is not installed (an application
//! removed since) is passed over: [`MimeApps::named_default`] tells it
//! apart, so Settings can say so. The specification also asks a default to
//! be associated with its type; GLib (so xdg-desktop-portal's OpenURI) and
//! xdg-utils do not check that (a default removed from its type, or whose
//! entry does not list it, is still theirs), and the answer here is theirs,
//! so that every program opens the same one. What Settings writes is
//! associated all the same ([`with_default`]).
//!
//! Types are matched exactly (no subclasses or aliases of the shared MIME
//! database): VictiDE asks for the types it writes.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::{Applications, Dirs};

/// The three groups of a `mimeapps.list`, by type (lowercased).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct List {
    pub defaults: HashMap<String, Vec<String>>,
    pub added: HashMap<String, Vec<String>>,
    pub removed: HashMap<String, Vec<String>>,
}

pub const DEFAULTS: &str = "Default Applications";
pub const ADDED: &str = "Added Associations";
pub const REMOVED: &str = "Removed Associations";

/// Reads a `mimeapps.list` (and `defaults.list`, `mimeinfo.cache`: their
/// one group is read as defaults).
pub fn parse(text: &str) -> List {
    let mut out = List::default();
    let mut group: Option<&mut HashMap<String, Vec<String>>> = None;
    for line in text.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        if l.starts_with('[') {
            group = match l {
                "[Default Applications]" | "[MIME Cache]" => Some(&mut out.defaults),
                "[Added Associations]" => Some(&mut out.added),
                "[Removed Associations]" => Some(&mut out.removed),
                _ => None,
            };
            continue;
        }
        let (Some(g), Some((k, v))) = (group.as_deref_mut(), l.split_once('=')) else {
            continue;
        };
        g.entry(k.trim().to_lowercase()).or_insert_with(|| ids(v));
    }
    out
}

/// A list value's desktop ids (`a.desktop;b.desktop;`).
fn ids(v: &str) -> Vec<String> {
    v.split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct File {
    path: PathBuf,
    /// Named `mimeapps.list`: its associations count.
    main: bool,
    list: List,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Level {
    files: Vec<File>,
    /// The applications folder of this level (an index of
    /// [`Dirs::applications`]).
    apps: Option<usize>,
    /// Its `mimeinfo.cache`: by type, the ids in the order to offer them.
    cache: HashMap<String, Vec<String>>,
}

/// Every `mimeapps.list` of the session, read once.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MimeApps {
    levels: Vec<Level>,
}

impl MimeApps {
    /// Reads the files of these folders (those that are not there are none).
    pub fn load(dirs: &Dirs) -> MimeApps {
        let read = |path: PathBuf, main: bool| -> Option<File> {
            let text = std::fs::read_to_string(&path).ok()?;
            Some(File {
                path,
                main,
                list: parse(&text),
            })
        };
        let files = |dir: &Path, legacy: bool| -> Vec<File> {
            let mut out: Vec<File> = dirs
                .desktops
                .iter()
                .filter_map(|d| read(dir.join(format!("{d}-mimeapps.list")), false))
                .collect();
            out.extend(read(dir.join("mimeapps.list"), true));
            if legacy {
                out.extend(read(dir.join("defaults.list"), false));
            }
            out
        };
        let mut levels = Vec::new();
        for d in std::iter::once(&dirs.config_home).chain(&dirs.config_dirs) {
            levels.push(Level {
                files: files(d, false),
                ..Level::default()
            });
        }
        for (i, d) in dirs.applications().iter().enumerate() {
            let cache = std::fs::read_to_string(d.join("mimeinfo.cache"))
                .map(|t| parse(&t).defaults)
                .unwrap_or_default();
            levels.push(Level {
                files: files(d, i > 0),
                apps: Some(i),
                cache,
            });
        }
        MimeApps { levels }
    }

    /// The applications associated with a type, most preferred first.
    pub fn associations(&self, apps: &Applications, mime: &str) -> Vec<String> {
        let mime = mime.to_lowercase();
        let mut removed: HashSet<String> = HashSet::new();
        let mut out: Vec<String> = Vec::new();
        let push = |id: &str, removed: &HashSet<String>, out: &mut Vec<String>| {
            let id = super::desktop_id(id);
            if !removed.contains(&id) && !out.contains(&id) && apps.get(&id).is_some() {
                out.push(id);
            }
        };
        for level in &self.levels {
            for f in level.files.iter().filter(|f| f.main) {
                for id in f.list.added.get(&mime).into_iter().flatten() {
                    push(id, &removed, &mut out);
                }
                for id in f.list.removed.get(&mime).into_iter().flatten() {
                    removed.insert(super::desktop_id(id));
                }
            }
            let Some(dir) = level.apps else { continue };
            // The folder's own entries that list the type: in its cache's
            // order, then any the cache does not know yet.
            let mut own: Vec<&str> = level
                .cache
                .get(&mime)
                .into_iter()
                .flatten()
                .map(String::as_str)
                .collect();
            let known: HashSet<String> = own.iter().map(|i| super::desktop_id(i)).collect();
            own.extend(
                apps.iter()
                    .filter(|e| e.dir == dir && !known.contains(&e.id))
                    .map(|e| e.id.as_str()),
            );
            for id in own {
                if apps.get(id).is_some_and(|e| e.dir == dir && e.claims(&mime)) {
                    push(id, &removed, &mut out);
                }
            }
        }
        out
    }

    /// The default application of a type: the first default of the files
    /// that is installed, else the first association.
    pub fn default_for(&self, apps: &Applications, mime: &str) -> Option<String> {
        let lower = mime.to_lowercase();
        for level in &self.levels {
            for f in &level.files {
                for id in f.list.defaults.get(&lower).into_iter().flatten() {
                    if let Some(e) = apps.get(id) {
                        return Some(e.id.clone());
                    }
                }
            }
        }
        self.associations(apps, mime).into_iter().next()
    }

    /// The first application the files name as the default of a type,
    /// whether it is installed or not, and the file that names it; `None`
    /// when no file names one. When it is not [`MimeApps::default_for`],
    /// the default chosen is not in effect (removed, or no longer
    /// associated).
    pub fn named_default(&self, mime: &str) -> Option<(String, PathBuf)> {
        let mime = mime.to_lowercase();
        self.levels.iter().flat_map(|l| &l.files).find_map(|f| {
            f.list
                .defaults
                .get(&mime)
                .and_then(|ids| ids.first())
                .map(|id| (super::desktop_id(id), f.path.clone()))
        })
    }

    /// The paths of the files read, most important first.
    pub fn files(&self) -> Vec<&Path> {
        self.levels
            .iter()
            .flat_map(|l| &l.files)
            .map(|f| f.path.as_path())
            .collect()
    }
}

// ── writing ─────────────────────────────────────────────────────────────

/// `text` (a `mimeapps.list`; "" when there is none) with `id` the default
/// of every one of `types`, first among the `[Added Associations]` of
/// those of `associate` (a default must be associated with its type: the
/// types its entry does not list), and taken out of `[Removed
/// Associations]` of `types`. Every other line is kept as it was: comments,
/// blank lines, other types, their order.
pub fn with_default(text: &str, types: &[String], id: &str, associate: &[String]) -> String {
    let mut doc = Lines::new(text);
    for t in types {
        doc.set(DEFAULTS, t, &format!("{id};"));
        doc.take_out(REMOVED, t, id);
    }
    for t in associate {
        doc.put_first(ADDED, t, id);
    }
    doc.text()
}

/// `text` (a desktop-specific `victi-mimeapps.list`) with `id` the default
/// of those of `types` it names a default for already; `None` when it
/// names none of them (it is left alone: such a file only overrides).
pub fn with_default_where_named(text: &str, types: &[String], id: &str) -> Option<String> {
    let mut doc = Lines::new(text);
    let mut changed = false;
    for t in types {
        if doc.find(DEFAULTS, t).is_some() {
            doc.set(DEFAULTS, t, &format!("{id};"));
            changed = true;
        }
    }
    changed.then(|| doc.text())
}

/// A key file as its lines, changed one key at a time.
struct Lines {
    lines: Vec<String>,
}

impl Lines {
    fn new(text: &str) -> Lines {
        Lines {
            lines: text.lines().map(str::to_owned).collect(),
        }
    }

    fn text(&self) -> String {
        let mut s = self.lines.join("\n");
        s.push('\n');
        s
    }

    /// The group's lines: its header, and the line after its last.
    fn group(&self, name: &str) -> Option<(usize, usize)> {
        let header = format!("[{name}]");
        let start = self.lines.iter().position(|l| l.trim() == header)?;
        let end = self.lines[start + 1..]
            .iter()
            .position(|l| l.trim_start().starts_with('['))
            .map_or(self.lines.len(), |p| start + 1 + p);
        Some((start, end))
    }

    /// The line of a key in a group (types are matched without case).
    fn find(&self, group: &str, key: &str) -> Option<usize> {
        let (start, end) = self.group(group)?;
        (start + 1..end).find(|&i| {
            let l = self.lines[i].trim();
            !l.starts_with('#')
                && l.split_once('=')
                    .is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(key))
        })
    }

    /// Sets a key: its line replaced where it is, or added after the last
    /// key of the group, or in the group made at the end.
    fn set(&mut self, group: &str, key: &str, value: &str) {
        if let Some(i) = self.find(group, key) {
            let k = self.lines[i].split_once('=').map_or(key, |(k, _)| k.trim()).to_owned();
            self.lines[i] = format!("{k}={value}");
            return;
        }
        let line = format!("{key}={value}");
        match self.group(group) {
            Some((start, end)) => {
                let last = (start + 1..end)
                    .rev()
                    .find(|&i| {
                        let l = self.lines[i].trim();
                        !l.is_empty() && !l.starts_with('#')
                    })
                    .unwrap_or(start);
                self.lines.insert(last + 1, line);
            }
            None => {
                if self.lines.last().is_some_and(|l| !l.trim().is_empty()) {
                    self.lines.push(String::new());
                }
                self.lines.push(format!("[{group}]"));
                self.lines.push(line);
            }
        }
    }

    fn list(&self, i: usize) -> Vec<String> {
        self.lines[i].split_once('=').map(|(_, v)| ids(v)).unwrap_or_default()
    }

    /// `id` first in a key's list (moved there, or added).
    fn put_first(&mut self, group: &str, key: &str, id: &str) {
        let mut list = self.find(group, key).map(|i| self.list(i)).unwrap_or_default();
        list.retain(|x| super::desktop_id(x) != super::desktop_id(id));
        list.insert(0, id.to_owned());
        self.set(group, key, &(list.join(";") + ";"));
    }

    /// `id` out of a key's list; the line goes with the last one.
    fn take_out(&mut self, group: &str, key: &str, id: &str) {
        let Some(i) = self.find(group, key) else { return };
        let mut list = self.list(i);
        let n = list.len();
        list.retain(|x| super::desktop_id(x) != super::desktop_id(id));
        if list.len() == n {
            return;
        }
        if list.is_empty() {
            self.lines.remove(i);
        } else {
            let k = self.lines[i].split_once('=').map_or(key, |(k, _)| k.trim()).to_owned();
            self.lines[i] = format!("{k}={};", list.join(";"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{app, write};
    use super::super::{Locale, desktops};
    use super::*;

    /// A tree: the user's config and data folders, a system config folder
    /// and a system data folder.
    struct Tree {
        _d: tempfile::TempDir,
        dirs: Dirs,
    }

    impl Tree {
        fn new() -> Tree {
            let d = tempfile::tempdir().unwrap();
            let p = d.path();
            let dirs = Dirs {
                config_home: p.join("home/.config"),
                config_dirs: vec![p.join("etc/xdg")],
                data_home: p.join("home/.local/share"),
                data_dirs: vec![p.join("usr/share")],
                desktops: desktops("victi:X-victi"),
            };
            Tree { _d: d, dirs }
        }
        fn sys_app(&self, id: &str, text: &str) {
            write(&self.dirs.data_dirs[0].join("applications"), id, text);
        }
        fn user_app(&self, id: &str, text: &str) {
            write(&self.dirs.data_home.join("applications"), id, text);
        }
        fn config(&self, name: &str, text: &str) {
            write(&self.dirs.config_home, name, text);
        }
        fn etc(&self, name: &str, text: &str) {
            write(&self.dirs.config_dirs[0], name, text);
        }
        fn sys_list(&self, name: &str, text: &str) {
            write(&self.dirs.data_dirs[0].join("applications"), name, text);
        }
        fn read(&self) -> (MimeApps, Applications) {
            (
                MimeApps::load(&self.dirs),
                Applications::scan(self.dirs.applications(), &Locale::default(), &|_| true),
            )
        }
    }

    const HTTP: &str = "x-scheme-handler/http";

    fn browsers(t: &Tree) {
        t.sys_app(
            "firefox.desktop",
            &app("Firefox", "MimeType=x-scheme-handler/http;text/html;\n"),
        );
        t.sys_app(
            "chromium.desktop",
            &app("Chromium", "MimeType=x-scheme-handler/http;text/html;\n"),
        );
        t.sys_app(
            "epiphany.desktop",
            &app("Epiphany", "MimeType=x-scheme-handler/http;\n"),
        );
    }

    #[test]
    fn the_files_are_read_in_their_order_of_precedence() {
        let t = Tree::new();
        browsers(&t);
        let (m, a) = t.read();
        // No default anywhere: the first association, by id in its folder.
        assert_eq!(m.default_for(&a, HTTP).as_deref(), Some("chromium.desktop"));
        assert_eq!(m.named_default(HTTP), None);
        // The distribution's default, then the administrator's, then the
        // user's, then the user's for this desktop: each over the last.
        t.sys_list(
            "mimeapps.list",
            "[Default Applications]\nx-scheme-handler/http=epiphany.desktop\n",
        );
        let (m, a) = t.read();
        assert_eq!(m.default_for(&a, HTTP).as_deref(), Some("epiphany.desktop"));
        t.etc(
            "mimeapps.list",
            "[Default Applications]\nx-scheme-handler/http=firefox.desktop;\n",
        );
        let (m, a) = t.read();
        assert_eq!(m.default_for(&a, HTTP).as_deref(), Some("firefox.desktop"));
        t.config(
            "mimeapps.list",
            "[Default Applications]\nx-scheme-handler/http=chromium.desktop\n",
        );
        let (m, a) = t.read();
        assert_eq!(m.default_for(&a, HTTP).as_deref(), Some("chromium.desktop"));
        t.config(
            "victi-mimeapps.list",
            "[Default Applications]\nX-Scheme-Handler/HTTP=epiphany.desktop;\n",
        );
        let (m, a) = t.read();
        assert_eq!(m.default_for(&a, HTTP).as_deref(), Some("epiphany.desktop"));
        assert_eq!(
            m.named_default(HTTP)
                .map(|(id, p)| (id, p.file_name().unwrap().to_owned())),
            Some(("epiphany.desktop".into(), "victi-mimeapps.list".into()))
        );
        // The desktop's file in the system folder is under the user's own.
        std::fs::remove_file(t.dirs.config_home.join("victi-mimeapps.list")).unwrap();
        t.etc(
            "victi-mimeapps.list",
            "[Default Applications]\nx-scheme-handler/http=epiphany.desktop\n",
        );
        let (m, a) = t.read();
        assert_eq!(m.default_for(&a, HTTP).as_deref(), Some("chromium.desktop"));
    }

    #[test]
    fn a_default_that_is_gone_is_passed_over_and_one_removed_is_not() {
        let t = Tree::new();
        browsers(&t);
        t.etc(
            "mimeapps.list",
            "[Default Applications]\nx-scheme-handler/http=firefox.desktop\n",
        );
        // Not installed: the next of the list, then the next file.
        t.config(
            "mimeapps.list",
            "[Default Applications]\nx-scheme-handler/http=gone.desktop;epiphany.desktop;\n",
        );
        let (m, a) = t.read();
        assert_eq!(m.default_for(&a, HTTP).as_deref(), Some("epiphany.desktop"));
        assert_eq!(m.named_default(HTTP).unwrap().0, "gone.desktop");
        t.config(
            "mimeapps.list",
            "[Default Applications]\nx-scheme-handler/http=gone.desktop\n",
        );
        let (m, a) = t.read();
        assert_eq!(m.default_for(&a, HTTP).as_deref(), Some("firefox.desktop"));
        // Deleted by the user (Hidden): the same.
        t.config(
            "mimeapps.list",
            "[Default Applications]\nx-scheme-handler/http=epiphany.desktop\n",
        );
        t.user_app("epiphany.desktop", &app("Epiphany", "Hidden=true\n"));
        let (m, a) = t.read();
        assert_eq!(m.default_for(&a, HTTP).as_deref(), Some("firefox.desktop"));
        // Removed from the type in the user's file: no longer among the
        // associations, but still the default, as GLib and xdg-utils have
        // it (they look only for the entry).
        t.config(
            "mimeapps.list",
            "[Default Applications]\nx-scheme-handler/http=chromium.desktop\n\n[Removed Associations]\nx-scheme-handler/http=chromium.desktop;firefox.desktop;\n",
        );
        let (m, a) = t.read();
        assert_eq!(m.associations(&a, HTTP), Vec::<String>::new());
        assert_eq!(m.default_for(&a, HTTP).as_deref(), Some("chromium.desktop"));
        // An added association makes a program that does not list the type
        // one of its programs, first.
        t.sys_app("lynx.desktop", &app("Lynx", "Terminal=true\n"));
        t.config(
            "mimeapps.list",
            "[Added Associations]\nx-scheme-handler/http=lynx.desktop;\n[Removed Associations]\nx-scheme-handler/http=firefox.desktop\n",
        );
        let (m, a) = t.read();
        assert_eq!(m.associations(&a, HTTP), ["lynx.desktop", "chromium.desktop"]);
        assert_eq!(
            m.default_for(&a, HTTP).as_deref(),
            Some("firefox.desktop"),
            "the system's default"
        );
        t.etc("mimeapps.list", "");
        let (m, a) = t.read();
        assert_eq!(
            m.default_for(&a, HTTP).as_deref(),
            Some("lynx.desktop"),
            "no default: the first association"
        );
        // A removal in a desktop-specific file counts for nothing.
        t.config("mimeapps.list", "");
        t.config(
            "victi-mimeapps.list",
            "[Removed Associations]\nx-scheme-handler/http=chromium.desktop\n",
        );
        let (m, a) = t.read();
        assert_eq!(m.associations(&a, HTTP), ["chromium.desktop", "firefox.desktop"]);
    }

    #[test]
    fn the_folders_entries_follow_their_cache_order() {
        let t = Tree::new();
        browsers(&t);
        t.sys_list(
            "mimeinfo.cache",
            "[MIME Cache]\nx-scheme-handler/http=firefox.desktop;epiphany.desktop;chromium.desktop;\n",
        );
        let (m, a) = t.read();
        assert_eq!(
            m.associations(&a, HTTP),
            ["firefox.desktop", "epiphany.desktop", "chromium.desktop"]
        );
        // The user's own entry comes first (its folder is more important),
        // and one the cache names that no longer lists the type is not one.
        t.user_app("w3m.desktop", &app("w3m", "MimeType=x-scheme-handler/http;\n"));
        t.user_app("firefox.desktop", &app("Firefox", "MimeType=text/html;\n"));
        let (m, a) = t.read();
        assert_eq!(
            m.associations(&a, HTTP),
            ["w3m.desktop", "epiphany.desktop", "chromium.desktop"]
        );
        // The older defaults.list, at the lowest level.
        t.sys_list(
            "defaults.list",
            "[Default Applications]\nx-scheme-handler/http=chromium.desktop\n",
        );
        let (m, a) = t.read();
        assert_eq!(m.default_for(&a, HTTP).as_deref(), Some("chromium.desktop"));
    }

    fn types(t: &[&str]) -> Vec<String> {
        t.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn a_default_is_written_keeping_every_other_line() {
        let before = "# my associations\n[Added Associations]\ntext/plain=gedit.desktop;\n\n[Default Applications]\n# browsers\nx-scheme-handler/http=chromium.desktop\nimage/png=eog.desktop;\n\n[Removed Associations]\nx-scheme-handler/https=firefox.desktop;chromium.desktop;\ntext/html=firefox.desktop;\n";
        let after = with_default(
            before,
            &types(&["x-scheme-handler/http", "x-scheme-handler/https", "text/html"]),
            "firefox.desktop",
            &types(&["x-scheme-handler/about"]),
        );
        assert_eq!(
            after,
            "# my associations\n[Added Associations]\ntext/plain=gedit.desktop;\nx-scheme-handler/about=firefox.desktop;\n\n[Default Applications]\n# browsers\nx-scheme-handler/http=firefox.desktop;\nimage/png=eog.desktop;\nx-scheme-handler/https=firefox.desktop;\ntext/html=firefox.desktop;\n\n[Removed Associations]\nx-scheme-handler/https=chromium.desktop;\n"
        );
        // Again: nothing more changes.
        assert_eq!(
            with_default(
                &after,
                &types(&["x-scheme-handler/http", "x-scheme-handler/https", "text/html"]),
                "firefox.desktop",
                &types(&["x-scheme-handler/about"]),
            ),
            after
        );
        // No file: the groups made.
        assert_eq!(
            with_default("", &types(&["image/png", "image/jpeg"]), "eog.desktop", &[]),
            "[Default Applications]\nimage/png=eog.desktop;\nimage/jpeg=eog.desktop;\n"
        );
        // An added association moved to the front, not repeated.
        assert_eq!(
            with_default(
                "[Added Associations]\nimage/png=gimp.desktop;eog.desktop;\n",
                &types(&["image/png"]),
                "eog.desktop",
                &types(&["image/png"]),
            ),
            "[Added Associations]\nimage/png=eog.desktop;gimp.desktop;\n\n[Default Applications]\nimage/png=eog.desktop;\n"
        );
        // A file without a final newline, and other groups after.
        assert_eq!(
            with_default(
                "[Default Applications]\na/b=x.desktop\n[X-Other]\nk=v",
                &types(&["c/d"]),
                "y.desktop",
                &[]
            ),
            "[Default Applications]\na/b=x.desktop\nc/d=y.desktop;\n[X-Other]\nk=v\n"
        );
    }

    #[test]
    fn a_desktop_file_is_changed_only_where_it_names_a_default() {
        let t = types(&["image/png", "image/jpeg"]);
        assert_eq!(
            with_default_where_named("[Default Applications]\ntext/plain=x.desktop\n", &t, "eog.desktop"),
            None
        );
        assert_eq!(
            with_default_where_named(
                "# mine\n[Default Applications]\nimage/jpeg=gimp.desktop\n",
                &t,
                "eog.desktop"
            )
            .as_deref(),
            Some("# mine\n[Default Applications]\nimage/jpeg=eog.desktop;\n")
        );
    }

    #[test]
    fn what_is_written_is_what_is_read() {
        let t = Tree::new();
        browsers(&t);
        t.etc("mimeapps.list", "[Removed Associations]\ntext/html=epiphany.desktop\n");
        t.config(
            "mimeapps.list",
            "[Default Applications]\nx-scheme-handler/http=chromium.desktop\n",
        );
        let (m, a) = t.read();
        // Epiphany does not list text/html, and the system removed it: it
        // is added as an association, so it is the default after.
        let group = types(&[HTTP, "text/html"]);
        let assoc: Vec<String> = group
            .iter()
            .filter(|ty| !m.associations(&a, ty).contains(&"epiphany.desktop".to_owned()))
            .cloned()
            .collect();
        assert_eq!(assoc, ["text/html"]);
        let path = t.dirs.user_mimeapps();
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, with_default(&text, &group, "epiphany.desktop", &assoc)).unwrap();
        let (m, a) = t.read();
        for ty in &group {
            assert_eq!(m.default_for(&a, ty).as_deref(), Some("epiphany.desktop"), "{ty}");
        }
    }
}
