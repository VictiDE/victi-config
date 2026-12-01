//! The default applications as `victi_config::xdg` finds them, against the
//! programs everything else asks: GLib's `gio mime` (what xdg-desktop-portal's
//! OpenURI and GTK programs use) and xdg-utils' `xdg-mime query default`
//! (what `xdg-open` uses), on the same folders. A program that is not
//! installed is said and skipped.

use std::path::Path;
use std::process::Command;

use victi_config::xdg::mimeapps::{self, MimeApps};
use victi_config::xdg::{Applications, Dirs, Locale, desktops};

fn write(dir: &Path, name: &str, text: &str) {
    let path = dir.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

struct Tree {
    d: tempfile::TempDir,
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
        let apps = dirs.data_dirs[0].join("applications");
        // `env` is there everywhere, and is no shell builtin: GLib and xdg-utils
        // look for the program.
        for (id, name) in [
            ("firefox", "Firefox"),
            ("chromium", "Chromium"),
            ("epiphany", "Epiphany"),
        ] {
            write(
                &apps,
                &format!("{id}.desktop"),
                &format!(
                    "[Desktop Entry]\nType=Application\nName={name}\nExec=env %u\nMimeType=x-scheme-handler/http;x-scheme-handler/https;text/html;\n"
                ),
            );
        }
        write(
            &apps,
            "mimeinfo.cache",
            "[MIME Cache]\nx-scheme-handler/http=epiphany.desktop;chromium.desktop;firefox.desktop;\nx-scheme-handler/https=epiphany.desktop;chromium.desktop;firefox.desktop;\ntext/html=epiphany.desktop;chromium.desktop;firefox.desktop;\n",
        );
        std::fs::create_dir_all(&dirs.config_home).unwrap();
        std::fs::create_dir_all(dirs.data_home.join("applications")).unwrap();
        Tree { d, dirs }
    }

    fn ours(&self, mime: &str) -> Option<String> {
        let apps = Applications::load(&self.dirs, &Locale::default());
        MimeApps::load(&self.dirs).default_for(&apps, mime)
    }

    fn command(&self, program: &str) -> Command {
        let mut c = Command::new(program);
        let join = |v: &[std::path::PathBuf]| v.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join(":");
        c.env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("HOME", self.d.path().join("home"))
            .env("LANG", "C.UTF-8")
            .env("XDG_CONFIG_HOME", &self.dirs.config_home)
            .env("XDG_CONFIG_DIRS", join(&self.dirs.config_dirs))
            .env("XDG_DATA_HOME", &self.dirs.data_home)
            .env("XDG_DATA_DIRS", join(&self.dirs.data_dirs))
            .env("XDG_CURRENT_DESKTOP", "victi:X-victi");
        c
    }

    /// GLib's default (`None`: it has none).
    fn gio(&self, mime: &str) -> Option<String> {
        let out = self.command("gio").args(["mime", mime]).output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        let first = text.lines().next().unwrap_or("");
        if !first.starts_with("Default application") {
            return None;
        }
        first.rsplit(": ").next().map(|s| s.trim().to_owned())
    }

    /// xdg-utils' default.
    fn xdg_mime(&self, mime: &str) -> Option<String> {
        let out = self
            .command("xdg-mime")
            .args(["query", "default", mime])
            .output()
            .unwrap();
        Some(String::from_utf8_lossy(&out.stdout).trim().to_owned()).filter(|s| !s.is_empty())
    }
}

fn installed(program: &str) -> bool {
    let there = victi_config::xdg::on_path(program);
    if !there {
        eprintln!("{program} is not installed: not compared with it");
    }
    there
}

const HTTP: &str = "x-scheme-handler/http";

/// Every scene of a tree: the default here, GLib's, and (where it reads
/// what the scene has) xdg-utils'.
fn agree(t: &Tree, mime: &str, expected: Option<&str>, xdg_utils_too: bool) {
    assert_eq!(t.ours(mime).as_deref(), expected, "ours, {mime}");
    if installed("gio") {
        assert_eq!(t.gio(mime).as_deref(), expected, "GLib, {mime}");
    }
    if xdg_utils_too && installed("xdg-mime") {
        assert_eq!(t.xdg_mime(mime).as_deref(), expected, "xdg-utils, {mime}");
    }
}

#[test]
fn the_default_is_the_one_glib_and_xdg_utils_find() {
    let t = Tree::new();
    // No default: the first of the folder's cache (xdg-utils reads the
    // cache too).
    agree(&t, HTTP, Some("epiphany.desktop"), true);
    // The system's default, the user's over it, the user's desktop's over that.
    write(
        &t.dirs.config_dirs[0],
        "mimeapps.list",
        "[Default Applications]\nx-scheme-handler/http=chromium.desktop\n",
    );
    agree(&t, HTTP, Some("chromium.desktop"), true);
    write(
        &t.dirs.config_home,
        "mimeapps.list",
        "[Default Applications]\nx-scheme-handler/http=firefox.desktop;\n",
    );
    agree(&t, HTTP, Some("firefox.desktop"), true);
    write(
        &t.dirs.config_home,
        "victi-mimeapps.list",
        "[Default Applications]\nx-scheme-handler/http=epiphany.desktop;\n",
    );
    agree(&t, HTTP, Some("epiphany.desktop"), true);
    std::fs::remove_file(t.dirs.config_home.join("victi-mimeapps.list")).unwrap();
    // A default no longer installed: the next of its list.
    write(
        &t.dirs.config_home,
        "mimeapps.list",
        "[Default Applications]\nx-scheme-handler/http=gone.desktop;firefox.desktop;\n",
    );
    agree(&t, HTTP, Some("firefox.desktop"), true);
    // Removed from the type by the user: still the default (GLib and
    // xdg-utils only look for the entry), though no longer associated.
    write(
        &t.dirs.config_home,
        "mimeapps.list",
        "[Default Applications]\nx-scheme-handler/http=firefox.desktop\n[Removed Associations]\nx-scheme-handler/http=firefox.desktop;\n",
    );
    agree(&t, HTTP, Some("firefox.desktop"), true);
    // An entry that does not list the type, named as its default: the same.
    write(
        &t.dirs.data_dirs[0].join("applications"),
        "lynx.desktop",
        "[Desktop Entry]\nType=Application\nName=Lynx\nExec=env %u\n",
    );
    write(
        &t.dirs.config_home,
        "mimeapps.list",
        "[Default Applications]\nx-scheme-handler/http=lynx.desktop\n",
    );
    agree(&t, HTTP, Some("lynx.desktop"), true);
    // The one difference, on purpose: an entry the user deleted
    // (`Hidden=true` in their own folder, which the Desktop Entry
    // Specification says means deleted) is passed over here, and the next
    // default taken; GLib 2.90 and xdg-utils 1.2 still name it. Settings
    // says that default is gone and offers the others.
    write(
        &t.dirs.data_home.join("applications"),
        "lynx.desktop",
        "[Desktop Entry]\nType=Application\nName=Lynx\nExec=env %u\nHidden=true\n",
    );
    assert_eq!(t.ours(HTTP).as_deref(), Some("chromium.desktop"));
}

#[test]
fn what_settings_writes_is_what_glib_and_xdg_utils_read() {
    let t = Tree::new();
    write(
        &t.dirs.config_home,
        "mimeapps.list",
        "# kept\n[Default Applications]\nx-scheme-handler/http=chromium.desktop\nimage/png=eog.desktop;\n[Removed Associations]\ntext/html=firefox.desktop;\n",
    );
    write(
        &t.dirs.config_home,
        "victi-mimeapps.list",
        "[Default Applications]\nx-scheme-handler/https=epiphany.desktop\n",
    );
    let group: Vec<String> = [
        "x-scheme-handler/http",
        "x-scheme-handler/https",
        "text/html",
        "x-scheme-handler/about",
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect();
    let apps = Applications::load(&t.dirs, &Locale::default());
    let m = MimeApps::load(&t.dirs);
    let associate: Vec<String> = group
        .iter()
        .filter(|ty| !m.associations(&apps, ty).contains(&"firefox.desktop".to_owned()))
        .cloned()
        .collect();
    assert_eq!(associate, ["text/html", "x-scheme-handler/about"]);
    let path = t.dirs.user_mimeapps();
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(
        &path,
        mimeapps::with_default(&text, &group, "firefox.desktop", &associate),
    )
    .unwrap();
    let own = t.dirs.config_home.join("victi-mimeapps.list");
    let text = std::fs::read_to_string(&own).unwrap();
    std::fs::write(
        &own,
        mimeapps::with_default_where_named(&text, &group, "firefox.desktop").unwrap(),
    )
    .unwrap();
    for ty in &group {
        // xdg-utils does not read added associations nor removals, but
        // takes the default as written.
        agree(&t, ty, Some("firefox.desktop"), true);
    }
    assert!(
        std::fs::read_to_string(&path)
            .unwrap()
            .contains("image/png=eog.desktop;")
    );
}
