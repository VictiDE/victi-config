//! The freedesktop.org standards by which one program picks another: the
//! installed applications (the Desktop Entry Specification), the default
//! application of a type (the MIME Applications Associations
//! Specification, `mimeapps.list`) and the default terminal (the proposed
//! xdg-terminal-exec specification, `xdg-terminals.list`).
//!
//! These are not VictiDE's own settings: every program that follows the
//! standards reads the same files (GLib, so xdg-desktop-portal's OpenURI and
//! GTK programs; xdg-utils' `xdg-open`; Qt through them). VictiDE's parts
//! read them here, so that the shell, the window manager and Settings all
//! come to the answer any other program comes to:
//!
//! * [`Dirs`]: the folders, from `XDG_*` and `XDG_CURRENT_DESKTOP`.
//! * [`Applications`]: the desktop entries of `applications/` in the data
//!   folders, by desktop id.
//! * [`mimeapps`]: the default application of a type, the applications
//!   associated with it, and `mimeapps.list` changed to make one the
//!   default.
//! * [`terminals`]: the default terminal, and `xdg-terminals.list` changed
//!   to make one the default.
//! * [`exec`]: an entry's `Exec=` as the words to run, with files or URLs.
//!
//! Nothing here writes a file: the functions that change a list return its
//! new text, and the caller writes it (atomically, in the user's folder).

pub mod exec;
pub mod mimeapps;
pub mod terminals;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The folders the standards read, and the desktops in use.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Dirs {
    /// `$XDG_CONFIG_HOME` (`~/.config`): the user's `mimeapps.list` and
    /// `xdg-terminals.list`.
    pub config_home: PathBuf,
    /// `$XDG_CONFIG_DIRS` (`/etc/xdg`), most important first.
    pub config_dirs: Vec<PathBuf>,
    /// `$XDG_DATA_HOME` (`~/.local/share`).
    pub data_home: PathBuf,
    /// `$XDG_DATA_DIRS` (`/usr/local/share:/usr/share`), most important first.
    pub data_dirs: Vec<PathBuf>,
    /// `$XDG_CURRENT_DESKTOP`'s names, lowercased, in order: VictiDE's
    /// session says `victi:X-victi`, so `victi-mimeapps.list` and
    /// `x-victi-mimeapps.list` are read before `mimeapps.list`.
    pub desktops: Vec<String>,
}

impl Dirs {
    /// From the environment, with the Base Directory Specification's
    /// defaults (a relative path in a variable is ignored, as it says).
    pub fn from_env() -> Dirs {
        let var = |n: &str| std::env::var(n).ok().filter(|v| !v.is_empty());
        let home = var("HOME").map(PathBuf::from).unwrap_or_default();
        let one = |n: &str, default: &str| {
            var(n)
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .unwrap_or_else(|| home.join(default))
        };
        let list = |n: &str, default: &str| -> Vec<PathBuf> {
            let v = var(n).unwrap_or_else(|| default.to_owned());
            let out: Vec<PathBuf> = v.split(':').map(PathBuf::from).filter(|p| p.is_absolute()).collect();
            if out.is_empty() {
                default.split(':').map(PathBuf::from).collect()
            } else {
                out
            }
        };
        Dirs {
            config_home: one("XDG_CONFIG_HOME", ".config"),
            config_dirs: list("XDG_CONFIG_DIRS", "/etc/xdg"),
            data_home: one("XDG_DATA_HOME", ".local/share"),
            data_dirs: list("XDG_DATA_DIRS", "/usr/local/share:/usr/share"),
            desktops: desktops(&var("XDG_CURRENT_DESKTOP").unwrap_or_default()),
        }
    }

    /// The folders of desktop entries: `applications/` of the user's data
    /// folder, then of each system one; one named twice is read once.
    pub fn applications(&self) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = Vec::new();
        for d in std::iter::once(&self.data_home).chain(&self.data_dirs) {
            let a = d.join("applications");
            if !out.iter().any(|o| o.components().eq(a.components())) {
                out.push(a);
            }
        }
        out
    }

    /// The user's `mimeapps.list`, the file a choice is written to.
    pub fn user_mimeapps(&self) -> PathBuf {
        self.config_home.join("mimeapps.list")
    }

    /// The user's `xdg-terminals.list`, the file a terminal is chosen in.
    pub fn user_terminals(&self) -> PathBuf {
        self.config_home.join("xdg-terminals.list")
    }

    /// The user's desktop-specific files named `NAME` (`victi-NAME`, …),
    /// which are read before it.
    pub fn user_desktop_files(&self, name: &str) -> Vec<PathBuf> {
        self.desktops
            .iter()
            .map(|d| self.config_home.join(format!("{d}-{name}")))
            .collect()
    }
}

/// `XDG_CURRENT_DESKTOP`'s names, lowercased, as the file names use them.
pub fn desktops(value: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for d in value.split(':').map(str::trim).filter(|d| !d.is_empty()) {
        let d = d.to_lowercase();
        if !out.contains(&d) {
            out.push(d);
        }
    }
    out
}

/// A locale as `LANG` writes it: `de_AT.UTF-8@euro` is `de`, `AT`, `euro`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Locale {
    pub lang: String,
    pub country: String,
    pub modifier: String,
}

impl Locale {
    /// `LC_ALL`, `LC_MESSAGES`, then `LANG`: the first that is set.
    pub fn from_env() -> Locale {
        let v = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .filter_map(|n| std::env::var(n).ok())
            .find(|v| !v.is_empty())
            .unwrap_or_default();
        Locale::parse(&v)
    }

    pub fn parse(s: &str) -> Locale {
        if s == "C" || s == "POSIX" || s.starts_with("C.") {
            return Locale::default();
        }
        let (rest, modifier) = s.split_once('@').unwrap_or((s, ""));
        let rest = rest.split('.').next().unwrap_or("");
        let (lang, country) = rest.split_once('_').unwrap_or((rest, ""));
        Locale {
            lang: lang.to_owned(),
            country: country.to_owned(),
            modifier: modifier.to_owned(),
        }
    }

    /// The keys to look for, in the Desktop Entry Specification's order:
    /// `Name[lang_COUNTRY@MODIFIER]`, `Name[lang_COUNTRY]`,
    /// `Name[lang@MODIFIER]`, `Name[lang]`.
    fn keys(&self, key: &str) -> Vec<String> {
        let mut out = Vec::new();
        if self.lang.is_empty() {
            return out;
        }
        let (l, c, m) = (&self.lang, &self.country, &self.modifier);
        if !c.is_empty() && !m.is_empty() {
            out.push(format!("{key}[{l}_{c}@{m}]"));
        }
        if !c.is_empty() {
            out.push(format!("{key}[{l}_{c}]"));
        }
        if !m.is_empty() {
            out.push(format!("{key}[{l}@{m}]"));
        }
        out.push(format!("{key}[{l}]"));
        out
    }
}

/// One desktop entry, as far as choosing a program needs it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Entry {
    /// The desktop id, with `.desktop` (`org.mozilla.firefox.desktop`), as
    /// `mimeapps.list` and `xdg-terminals.list` name it; a file in a folder
    /// inside `applications/` has the folder in it (`kde-okular.desktop`).
    pub id: String,
    pub path: PathBuf,
    /// Which applications folder it is in (an index of
    /// [`Dirs::applications`]).
    pub dir: usize,
    /// `Name`, in the session's language.
    pub name: String,
    /// `GenericName`, in the session's language.
    pub generic_name: String,
    /// `Icon=`: a theme's icon name or a path ("" for none).
    pub icon: String,
    pub exec: String,
    /// `MimeType=`, lowercased.
    pub mime_types: Vec<String>,
    pub categories: Vec<String>,
    /// `Terminal=true`: it runs in a terminal.
    pub terminal: bool,
    pub no_display: bool,
    /// `Hidden=true`: the entry is deleted, and hides those of its id in
    /// less important folders.
    pub hidden: bool,
    /// `Type=Application`, with an `Exec`, and its `TryExec` program there.
    pub runnable: bool,
    pub only_show_in: Vec<String>,
    pub not_show_in: Vec<String>,
    /// `X-TerminalArgExec=` (or `TerminalArgExec=`): what a terminal puts
    /// before the command it runs; `None` when the entry does not say.
    pub terminal_arg_exec: Option<String>,
    /// Its actions (`[Desktop Action NAME]`): the name and its `Exec`.
    pub actions: Vec<(String, String)>,
}

impl Entry {
    /// Installed: not deleted, an application with something to run.
    pub fn installed(&self) -> bool {
        !self.hidden && self.runnable
    }

    /// `OnlyShowIn` and `NotShowIn` against these desktops (lowercased).
    pub fn shown_in(&self, desktops: &[String]) -> bool {
        let ours = |names: &[String]| names.iter().any(|n| desktops.iter().any(|d| d.eq_ignore_ascii_case(n)));
        (self.only_show_in.is_empty() || ours(&self.only_show_in)) && !ours(&self.not_show_in)
    }

    /// What a launcher or a menu of this desktop shows.
    pub fn shown(&self, desktops: &[String]) -> bool {
        self.installed() && !self.no_display && self.shown_in(desktops)
    }

    /// Whether its own `MimeType=` lists this type.
    pub fn claims(&self, mime: &str) -> bool {
        self.mime_types.iter().any(|m| m.eq_ignore_ascii_case(mime))
    }

    pub fn has_category(&self, c: &str) -> bool {
        self.categories.iter().any(|x| x == c)
    }
}

/// Whether a program is there: a path, or a name on `PATH`, that is an
/// executable file.
pub fn on_path(name: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let ok = |p: &Path| {
        p.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    if name.contains('/') {
        return Path::new(name).is_absolute() && ok(Path::new(name));
    }
    std::env::var_os("PATH").is_some_and(|path| std::env::split_paths(&path).any(|d| ok(&d.join(name))))
}

/// One file's `[Desktop Entry]` (`None`: not a desktop entry at all).
/// `exists` says whether `TryExec`'s program is there.
pub fn parse_entry(text: &str, id: &str, locale: &Locale, exists: &dyn Fn(&str) -> bool) -> Option<Entry> {
    let mut groups: Vec<(String, HashMap<&str, &str>)> = Vec::new();
    for line in text.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        if l.starts_with('[') && l.ends_with(']') {
            groups.push((l[1..l.len() - 1].to_owned(), HashMap::new()));
            continue;
        }
        if let (Some((_, keys)), Some((k, v))) = (groups.last_mut(), l.split_once('=')) {
            keys.entry(k.trim()).or_insert(v.trim());
        }
    }
    let keys = &groups.iter().find(|(g, _)| g == "Desktop Entry")?.1;
    let get = |k: &str| keys.get(k).map(|v| unescape(v));
    let local = |k: &str| {
        locale
            .keys(k)
            .iter()
            .find_map(|lk| keys.get(lk.as_str()))
            .map(|v| unescape(v))
            .or_else(|| get(k))
            .unwrap_or_default()
    };
    let yes = |k: &str| keys.get(k).is_some_and(|v| *v == "true");
    let list = |k: &str| -> Vec<String> { keys.get(k).map(|v| split_list(v)).unwrap_or_default() };
    let application = keys.get("Type").is_none_or(|t| *t == "Application");
    let exec = get("Exec").unwrap_or_default();
    let try_exec = get("TryExec").unwrap_or_default();
    // As GLib does: the program `Exec` starts must be there too, so an entry
    // left behind by a program removed since is not one.
    let program = exec::words(&exec).ok().and_then(|w| w.into_iter().next());
    let runnable = application && program.is_some_and(|p| exists(&p)) && (try_exec.is_empty() || exists(&try_exec));
    let action_names = list("Actions");
    let actions = action_names
        .iter()
        .filter_map(|a| {
            let g = &groups.iter().find(|(g, _)| *g == format!("Desktop Action {a}"))?.1;
            Some((a.clone(), g.get("Exec").map(|v| unescape(v))?))
        })
        .collect();
    Some(Entry {
        id: id.to_owned(),
        path: PathBuf::new(),
        dir: 0,
        name: Some(local("Name"))
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| id.trim_end_matches(".desktop").to_owned()),
        generic_name: local("GenericName"),
        icon: get("Icon").unwrap_or_default(),
        exec,
        mime_types: list("MimeType").into_iter().map(|m| m.to_lowercase()).collect(),
        categories: list("Categories"),
        terminal: yes("Terminal"),
        no_display: yes("NoDisplay"),
        hidden: yes("Hidden"),
        runnable,
        only_show_in: list("OnlyShowIn"),
        not_show_in: list("NotShowIn"),
        terminal_arg_exec: get("X-TerminalArgExec").or_else(|| get("TerminalArgExec")),
        actions,
    })
}

/// A string value's escapes: `\s`, `\n`, `\t`, `\r`, `\\`; any other
/// backslash stays (an `Exec` line's quoting is read afterwards).
pub fn unescape(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    let mut chars = v.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.peek() {
            Some('s') => out.push(' '),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            _ => {
                out.push('\\');
                continue;
            }
        }
        chars.next();
    }
    out
}

/// A list value (`GNOME;KDE;`), `\;` being a semicolon inside an item.
pub fn split_list(v: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = v.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some(';') => cur.push(';'),
                Some(o) => {
                    cur.push('\\');
                    cur.push(o);
                }
                None => {}
            },
            ';' => out.push(std::mem::take(&mut cur)),
            c => cur.push(c),
        }
    }
    out.push(cur);
    out.into_iter()
        .map(|s| unescape(s.trim()))
        .filter(|s| !s.is_empty())
        .collect()
}

/// The installed applications: every desktop entry of the applications
/// folders by its id, the first of each id (the user's own `foo.desktop`
/// over the system's; with `Hidden=true` it deletes the program).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Applications {
    /// The applications folders, most important first.
    pub dirs: Vec<PathBuf>,
    /// By id, the first of each; in folder order, then by id.
    list: Vec<Entry>,
    index: HashMap<String, usize>,
}

impl Applications {
    /// The session's applications, named in its language.
    pub fn load(dirs: &Dirs, locale: &Locale) -> Applications {
        Applications::scan(dirs.applications(), locale, &on_path)
    }

    /// The entries of these folders (`exists`: whether `TryExec`'s program is
    /// there).
    pub fn scan(app_dirs: Vec<PathBuf>, locale: &Locale, exists: &dyn Fn(&str) -> bool) -> Applications {
        let mut out = Applications {
            dirs: app_dirs.clone(),
            ..Applications::default()
        };
        for (n, dir) in app_dirs.iter().enumerate() {
            let mut files = Vec::new();
            collect(dir, "", 0, &mut files);
            files.sort();
            for (id, path) in files {
                if out.index.contains_key(&id) {
                    continue;
                }
                let Ok(text) = std::fs::read_to_string(&path) else {
                    continue;
                };
                let Some(mut e) = parse_entry(&text, &id, locale, exists) else {
                    continue;
                };
                e.path = path;
                e.dir = n;
                out.index.insert(id, out.list.len());
                out.list.push(e);
            }
        }
        out
    }

    /// An installed application by its id (`firefox.desktop`, or `firefox`).
    pub fn get(&self, id: &str) -> Option<&Entry> {
        self.entry(id).filter(|e| e.installed())
    }

    /// The entry of an id, installed or not (deleted with `Hidden`, its
    /// `TryExec` missing).
    pub fn entry(&self, id: &str) -> Option<&Entry> {
        let id = desktop_id(id);
        self.index.get(id.as_str()).map(|&i| &self.list[i])
    }

    /// Every installed application, in folder order, then by id.
    pub fn iter(&self) -> impl Iterator<Item = &Entry> {
        self.list.iter().filter(|e| e.installed())
    }
}

/// The words that open `target` (a file's path or a URL) in the default
/// application of the first of `types` that has one, as any program
/// following the standards would; one that runs in a terminal
/// (`Terminal=true`) in the default terminal. `None`: none of the types
/// has a default (the caller may leave it to `xdg-open`).
pub fn open_command(dirs: &Dirs, apps: &Applications, types: &[&str], target: &str) -> Option<Vec<String>> {
    let m = mimeapps::MimeApps::load(dirs);
    for t in types {
        let Some(e) = m.default_for(apps, t).and_then(|id| apps.get(&id)) else {
            continue;
        };
        let Ok(words) = exec::expand(e, &e.exec, &[target.to_owned()]) else {
            continue;
        };
        if e.terminal {
            return terminals::resolve(dirs, apps).map(|term| term.command(&words));
        }
        return Some(words);
    }
    None
}

/// An id with `.desktop` (`firefox` → `firefox.desktop`).
pub fn desktop_id(id: &str) -> String {
    let id = id.trim();
    if id.ends_with(".desktop") {
        id.to_owned()
    } else {
        format!("{id}.desktop")
    }
}

/// The `.desktop` files under `dir`, with their ids (a folder's name and a
/// `-` before the file's name, as the specification makes them).
fn collect(dir: &Path, prefix: &str, depth: usize, out: &mut Vec<(String, PathBuf)>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for f in rd.filter_map(Result::ok) {
        let path = f.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()).map(str::to_owned) else {
            continue;
        };
        let Ok(ft) = f.file_type() else { continue };
        if ft.is_dir() {
            if depth < 4 {
                collect(&path, &format!("{prefix}{name}-"), depth + 1, out);
            }
        } else if name.ends_with(".desktop") {
            out.push((format!("{prefix}{name}"), path));
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn write(dir: &Path, name: &str, text: &str) {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// A desktop entry with these lines after its name and `Exec`.
    pub fn app(name: &str, more: &str) -> String {
        format!(
            "[Desktop Entry]\nType=Application\nName={name}\nExec={}\n{more}",
            name.to_lowercase()
        )
    }

    #[test]
    fn the_folders_come_from_the_environments_values() {
        assert_eq!(desktops("victi:X-victi"), ["victi", "x-victi"]);
        assert_eq!(desktops(" GNOME::gnome "), ["gnome"]);
        let d = Dirs {
            data_home: "/h/.local/share".into(),
            data_dirs: vec!["/usr/share".into(), "/usr/share/".into(), "/opt/share".into()],
            config_home: "/h/.config".into(),
            desktops: desktops("victi:X-victi"),
            ..Dirs::default()
        };
        assert_eq!(
            d.applications(),
            [
                PathBuf::from("/h/.local/share/applications"),
                PathBuf::from("/usr/share/applications"),
                PathBuf::from("/opt/share/applications")
            ]
        );
        assert_eq!(
            d.user_desktop_files("mimeapps.list"),
            [
                PathBuf::from("/h/.config/victi-mimeapps.list"),
                PathBuf::from("/h/.config/x-victi-mimeapps.list")
            ]
        );
    }

    #[test]
    fn an_entry_says_what_it_opens_and_where_it_shows() {
        let text = "[Desktop Entry]\nType=Application\nName=Files\nName[de]=Dateien\nExec=nautilus --new-window %U\nIcon=org.gnome.Nautilus\nMimeType=inode/directory;Application/X-7z-Compressed;\nCategories=GNOME;System;FileManager;\nOnlyShowIn=GNOME;victi;\nActions=new-window;\n\n[Desktop Action new-window]\nName=New Window\nExec=nautilus --new-window\n";
        let e = parse_entry(
            text,
            "org.gnome.Nautilus.desktop",
            &Locale::parse("de_DE.UTF-8"),
            &|_| true,
        )
        .unwrap();
        assert_eq!(e.name, "Dateien");
        assert!(e.claims("inode/directory") && e.claims("application/x-7z-compressed"));
        assert!(e.has_category("FileManager"));
        assert!(e.shown(&desktops("victi:X-victi")));
        assert!(!e.shown(&desktops("KDE")));
        assert_eq!(
            e.actions,
            [("new-window".to_owned(), "nautilus --new-window".to_owned())]
        );
        // TryExec, NoDisplay, Hidden, another Type.
        let t = |more: &str| {
            parse_entry(&app("Foot", more), "foot.desktop", &Locale::default(), &|p| {
                p == "there" || p == "foot"
            })
            .unwrap()
        };
        assert!(t("TryExec=there\n").installed());
        assert!(!t("TryExec=gone\n").installed());
        assert!(t("NoDisplay=true\n").installed() && !t("NoDisplay=true\n").shown(&[]));
        assert!(!t("Hidden=true\n").installed());
        let link = parse_entry(
            "[Desktop Entry]\nType=Link\nName=L\nURL=x\n",
            "l.desktop",
            &Locale::default(),
            &|_| true,
        );
        assert!(!link.unwrap().installed());
        assert!(parse_entry("[Other]\nName=x\n", "x.desktop", &Locale::default(), &|_| true).is_none());
        // The program Exec names is not there (removed, its entry left).
        assert!(
            !parse_entry(&app("Gone", ""), "gone.desktop", &Locale::default(), &|p| p == "foot")
                .unwrap()
                .installed()
        );
        // An Exec's quoting survives the string escapes.
        let q = parse_entry(
            "[Desktop Entry]\nName=Q\nExec=sh -c \"echo \\\\\"hi\\\\\"\"\nX-TerminalArgExec=\n",
            "q.desktop",
            &Locale::default(),
            &|_| true,
        )
        .unwrap();
        assert_eq!(q.exec, "sh -c \"echo \\\"hi\\\"\"");
        assert_eq!(q.terminal_arg_exec.as_deref(), Some(""));
    }

    #[test]
    fn the_first_entry_of_an_id_wins_and_folders_make_ids() {
        let d = tempfile::tempdir().unwrap();
        let (user, system) = (d.path().join("user"), d.path().join("system"));
        write(&system, "foot.desktop", &app("Foot", ""));
        write(&system, "gone.desktop", &app("Gone", ""));
        write(&system, "kde/okular.desktop", &app("Okular", ""));
        write(&user, "foot.desktop", &app("My Foot", ""));
        write(&user, "gone.desktop", &app("Gone", "Hidden=true\n"));
        let a = Applications::scan(vec![user, system], &Locale::default(), &|_| true);
        assert_eq!(a.get("foot.desktop").unwrap().name, "My Foot");
        assert_eq!(a.get("foot").unwrap().dir, 0);
        assert!(a.get("gone.desktop").is_none(), "deleted by the user's Hidden entry");
        assert!(a.entry("gone.desktop").is_some_and(|e| e.hidden));
        assert_eq!(a.get("kde-okular.desktop").unwrap().dir, 1);
        let ids: Vec<&str> = a.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["foot.desktop", "kde-okular.desktop"]);
    }

    #[test]
    fn a_file_is_opened_in_its_types_default() {
        let d = tempfile::tempdir().unwrap();
        let dirs = Dirs {
            config_home: d.path().join("config"),
            data_home: d.path().join("data"),
            desktops: desktops("victi"),
            ..Dirs::default()
        };
        let apps_dir = dirs.data_home.join("applications");
        write(
            &apps_dir,
            "eog.desktop",
            &app("Eog", "MimeType=image/png;\n").replace("Exec=eog", "Exec=eog %U"),
        );
        write(
            &apps_dir,
            "vim.desktop",
            &app("Vim", "MimeType=text/plain;\nTerminal=true\n").replace("Exec=vim", "Exec=vim %F"),
        );
        write(
            &apps_dir,
            "foot.desktop",
            &app("Foot", "Categories=TerminalEmulator;\n"),
        );
        let apps = Applications::scan(dirs.applications(), &Locale::default(), &|_| true);
        let open = |types: &[&str], t: &str| open_command(&dirs, &apps, types, t);
        assert_eq!(open(&["image/png"], "/s.png").unwrap(), ["eog", "/s.png"]);
        assert_eq!(
            open(&["application/toml", "text/plain"], "/c/shell.toml").unwrap(),
            ["foot", "-e", "vim", "/c/shell.toml"]
        );
        assert_eq!(open(&["video/mp4"], "/v.mp4"), None);
    }
}
