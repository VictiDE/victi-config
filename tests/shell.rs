use std::path::{Path, PathBuf};

use victi_config::*;

fn file(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/files").join(name)
}

fn load(src: &str) -> Result<ShellConfig, ConfigError> {
    load_str::<ShellConfig>(Path::new("shell.toml"), src)
}

/// `src` must be rejected at `line` with a message containing `text`.
fn bad(src: &str, line: usize, text: &str) {
    let e = load(src).expect_err(src);
    assert_eq!(e.line, Some(line), "{src}: {e}");
    assert!(e.message.contains(text), "{src}: {e}");
    assert!(e.to_string().starts_with(&format!("shell.toml:{line}:")), "{e}");
}

fn good(src: &str) -> ShellConfig {
    load(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

#[test]
fn defaults_file_equals_defaults_in_code() {
    let c: ShellConfig = load_str(Path::new("shell.toml"), ShellConfig::DEFAULTS_TOML).unwrap();
    assert_eq!(c, ShellConfig::default());
}

#[test]
fn defaults() {
    let c = ShellConfig::default();
    assert_eq!(c.version, 2);
    assert!(c.bar.enabled);
    assert_eq!((c.bar.position, c.bar.height), (BarPosition::Top, 30));
    assert_eq!(c.bar.outputs, BarOutputs::All);
    use BarModule::*;
    assert_eq!(c.bar.modules_left, [Workspaces, Title]);
    assert_eq!(c.bar.modules_center, [Clock]);
    assert_eq!(c.bar.modules_right, [Tray, NightLight, Network, Volume, Battery]);
    assert_eq!((c.bar.clock.format.as_str(), c.bar.clock.show_date), ("%H:%M", true));
    assert!(c.notifications.enabled);
    assert_eq!(c.notifications.position, Corner::TopRight);
    assert_eq!((c.notifications.timeout_ms, c.notifications.max_visible), (5000, 5));
    assert!(!c.notifications.do_not_disturb);
    assert!(c.launcher.enabled);
    assert!(c.launcher.terminal.is_empty(), "the default terminal");
    assert_eq!(
        c.lock,
        LockConfig {
            idle_after: 300,
            monitors_off_after: 600,
            pam_service: "victi-lock".into(),
            lock_before_sleep: true,
            keep_warm: 60,
            follow_look: true,
            media_title: false
        }
    );
    assert_eq!(c.lock.idle_timeout(), Some(std::time::Duration::from_secs(300)));
    assert_eq!(c.lock.monitors_off_timeout(), Some(std::time::Duration::from_secs(600)));
    assert!(c.components.is_empty());
}

#[test]
fn missing_and_empty_file_are_defaults() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(load_dir::<ShellConfig>(d.path()).unwrap(), ShellConfig::default());
    assert_eq!(good(""), ShellConfig::default());
}

#[test]
fn good_file_layers_over_defaults() {
    let c = load_file::<ShellConfig>(&file("good-shell.toml")).unwrap();
    assert!(c.bar.enabled, "unset key keeps its default");
    assert_eq!((c.bar.position, c.bar.height), (BarPosition::Bottom, 32));
    assert_eq!(c.bar.outputs, BarOutputs::Named(vec!["DP-1".into(), "eDP-1".into()]));
    assert!(c.bar.outputs.includes("eDP-1") && !c.bar.outputs.includes("HDMI-A-1"));
    assert_eq!(c.bar.modules_left, [BarModule::Workspaces, BarModule::Title]);
    assert_eq!(c.bar.modules_center, [BarModule::Clock]);
    assert_eq!(
        c.bar.modules_right,
        [
            BarModule::Tray,
            BarModule::Network,
            BarModule::Volume,
            BarModule::Battery
        ]
    );
    assert_eq!(c.bar.clock.format, "%a %-d %b  %H:%M");
    assert!(c.bar.clock.show_date);
    assert_eq!(c.notifications.position, Corner::BottomLeft);
    assert_eq!((c.notifications.timeout_ms, c.notifications.max_visible), (0, 3));
    assert_eq!(c.launcher.terminal, ["foot", "--app-id", "launcher"]);
    assert_eq!(c.lock.idle_after, 0);
    assert_eq!(c.lock.idle_timeout(), None, "0 never locks when idle");
    assert_eq!(c.lock.pam_service, "system-local-login");
    assert!(c.lock.lock_before_sleep, "unset key keeps its default");
    assert_eq!(c.lock.keep_warm_for(), std::time::Duration::from_secs(60));
    assert_eq!(c.components.len(), 2);
    let w = &c.components["widgets"];
    assert!(w.enabled, "enabled defaults to true");
    assert_eq!(w.scene, "/usr/share/victi/widgets.scn");
    let o = &c.components["dock"];
    assert!(!o.enabled);
    assert_eq!(o.scene, "dock.scn");
}

#[test]
fn bad_files_report_the_line() {
    let e = load_file::<ShellConfig>(&file("bad-shell-module.toml")).unwrap_err();
    assert_eq!(e.line, Some(4));
    assert!(e.message.contains("unknown bar module \"weather\""), "{e}");
    assert!(e.to_string().contains("bad-shell-module.toml:4:"), "{e}");
    let e = load_file::<ShellConfig>(&file("bad-shell-module-twice.toml")).unwrap_err();
    assert_eq!(e.line, Some(5));
    assert!(
        e.message.contains("bar module \"clock\" is listed more than once"),
        "{e}"
    );
    let e = load_file::<ShellConfig>(&file("bad-shell-clock-format.toml")).unwrap_err();
    assert_eq!(e.line, Some(4));
    assert!(e.message.contains("unknown conversion \"%Q\""), "{e}");
    let e = load_file::<ShellConfig>(&file("bad-shell-component.toml")).unwrap_err();
    assert_eq!(e.line, Some(4));
    assert!(e.message.contains("missing field `scene`"), "{e}");
    let e = load_file::<ShellConfig>(&file("bad-shell-lock-pam-service.toml")).unwrap_err();
    assert_eq!(e.line, Some(5));
    assert!(
        e.message.contains("pam_service is the name of a file in /etc/pam.d"),
        "{e}"
    );
    assert!(e.to_string().contains("bad-shell-lock-pam-service.toml:5:"), "{e}");
}

#[test]
fn unknown_keys_are_errors_in_every_table() {
    bad("bogus = 1", 1, "unknown field `bogus`");
    bad("[bar]\nwidth = 1", 2, "unknown field `width`");
    bad("[bar.clock]\nseconds = true", 2, "unknown field `seconds`");
    bad("[notifications]\ncorner = \"top-left\"", 2, "unknown field `corner`");
    bad("[launcher]\nterm = [\"x\"]", 2, "unknown field `term`");
    bad("[lock]\nidle-after = 60", 2, "unknown field `idle-after`");
    bad(
        "[components]\nw = { scene = \"a\", extra = 1 }",
        2,
        "unknown field `extra`",
    );
}

#[test]
fn bar_rules() {
    bad("[bar]\nenabled = \"yes\"", 2, "invalid type");
    assert_eq!(good("[bar]\nposition = \"bottom\"").bar.position, BarPosition::Bottom);
    bad("[bar]\nposition = \"left\"", 2, "unknown variant `left`");
    good("[bar]\nheight = 16");
    good("[bar]\nheight = 256");
    bad("[bar]\nheight = 15", 2, "height must be between 16 and 256, found 15");
    bad("[bar]\nheight = 257", 2, "height must be between 16 and 256");
    bad("[bar]\nheight = 40.5", 2, "invalid type");

    assert_eq!(good("[bar]\noutputs = \"all\"").bar.outputs, BarOutputs::All);
    assert_eq!(
        good("[bar]\noutputs = [\"DP-1\"]").bar.outputs,
        BarOutputs::Named(vec!["DP-1".into()])
    );
    bad(
        "[bar]\noutputs = \"DP-1\"",
        2,
        "outputs must be \"all\" or a list of output names, found \"DP-1\"",
    );
    bad("[bar]\noutputs = []", 2, "outputs must not be an empty list");
    bad("[bar]\noutputs = [\"\"]", 2, "empty name");
    bad("[bar]\noutputs = [1]", 2, "invalid type");
    bad("[bar]\noutputs = true", 2, "all");
}

#[test]
fn bar_modules() {
    for m in [
        "workspaces",
        "title",
        "clock",
        "tray",
        "battery",
        "network",
        "volume",
        "night_light",
    ] {
        let c = good(&format!(
            "[bar]\nmodules_center = []\nmodules_right = []\nmodules_left = [\"{m}\"]"
        ));
        assert_eq!(c.bar.modules_left[0].to_string(), m);
        assert_eq!(m.parse::<BarModule>().unwrap().name(), m);
    }
    assert_eq!(BarModule::ALL.len(), 8);
    let e = "[bar]\nmodules_center = [\"clock\", \"Clock\"]";
    bad(
        e,
        2,
        "unknown bar module \"Clock\" (known: workspaces, title, clock, tray, battery, network, volume, night_light)",
    );
    bad("[bar]\nmodules_right = [\"\"]", 2, "unknown bar module \"\"");
    bad("[bar]\nmodules_left = \"clock\"", 2, "invalid type");
    bad("[bar]\nmodules_left = [3]", 2, "invalid type");
    // A side the file leaves out keeps its default, so a module moved there
    // from the default side is reported with a hint.
    bad(
        "[bar]\nmodules_left = [\"clock\"]",
        2,
        "also in a side this file does not set",
    );
    // An empty side is fine.
    assert!(good("[bar]\nmodules_center = []").bar.modules_center.is_empty());
    // Once only, across all three sides.
    bad(
        "[bar]\nmodules_left = [\"tray\", \"tray\"]",
        2,
        "bar module \"tray\" is listed more than once",
    );
    bad(
        "[bar]\nmodules_right = [\"volume\"]\n\nmodules_left = [\"title\", \"volume\"]",
        4,
        "bar module \"volume\" is listed more than once",
    );
}

#[test]
fn clock_format() {
    for f in [
        "%H:%M",
        "%H:%M:%S",
        "%a %e %b",
        "%-d/%m/%Y",
        "%I:%M %p",
        "100%%",
        "plain",
        "%_H",
        "%:z",
        "%F %T",
    ] {
        assert_eq!(good(&format!("[bar.clock]\nformat = \"{f}\"")).bar.clock.format, f);
    }
    bad("[bar.clock]\nformat = \"\"", 2, "format must not be empty");
    bad("[bar.clock]\nformat = \"%Q\"", 2, "unknown conversion \"%Q\"");
    bad("[bar.clock]\nformat = \"%-Q\"", 2, "unknown conversion \"%-Q\"");
    bad("[bar.clock]\nformat = \"%H:%\"", 2, "ends with a lone \"%\"");
    bad("[bar.clock]\nformat = \"%-\"", 2, "ends with a lone \"%-\"");
    bad("[bar.clock]\nformat = 24", 2, "invalid type");
    bad("[bar.clock]\nshow_date = 1", 2, "invalid type");
}

#[test]
fn notification_rules() {
    for (s, c) in [
        ("top-left", Corner::TopLeft),
        ("top-right", Corner::TopRight),
        ("bottom-left", Corner::BottomLeft),
        ("bottom-right", Corner::BottomRight),
    ] {
        assert_eq!(
            good(&format!("[notifications]\nposition = \"{s}\""))
                .notifications
                .position,
            c
        );
    }
    bad("[notifications]\nposition = \"center\"", 2, "unknown variant `center`");
    bad(
        "[notifications]\nposition = \"top_left\"",
        2,
        "unknown variant `top_left`",
    );
    good("[notifications]\ntimeout_ms = 0");
    good("[notifications]\ntimeout_ms = 600000");
    bad(
        "[notifications]\ntimeout_ms = -1",
        2,
        "timeout_ms must be between 0 and 600000, found -1",
    );
    bad(
        "[notifications]\ntimeout_ms = 600001",
        2,
        "timeout_ms must be between 0 and 600000",
    );
    good("[notifications]\nmax_visible = 1");
    good("[notifications]\nmax_visible = 20");
    bad(
        "[notifications]\nmax_visible = 0",
        2,
        "max_visible must be between 1 and 20, found 0",
    );
    bad(
        "[notifications]\nmax_visible = 21",
        2,
        "max_visible must be between 1 and 20",
    );
    bad("[notifications]\nenabled = \"on\"", 2, "invalid type");
}

#[test]
fn launcher_rules() {
    assert_eq!(
        good("[launcher]\nterminal = [\"alacritty\", \"-e\"]").launcher.terminal,
        ["alacritty", "-e"]
    );
    assert!(good("[launcher]\nterminal = []").launcher.terminal.is_empty());
    bad("[launcher]\nterminal = [\"\"]", 2, "terminal needs a non-empty command");
    bad("[launcher]\nterminal = \"foot\"", 2, "invalid type");
    bad("[launcher]\nenabled = 0", 2, "invalid type");
}

#[test]
fn dock_rules() {
    let d = ShellConfig::default().dock;
    assert!(d.enabled && d.launcher_button);
    assert_eq!(d.outputs, BarOutputs::All);
    assert!(d.pinned.is_empty(), "nothing is guessed to be installed");
    assert_eq!(
        (d.icon_size, d.magnification, d.hide),
        (44, 1.4, DockHide::UnderWindows)
    );
    let c = good(
        "[dock]\npinned = [\"foot\", \"org.mozilla.firefox.desktop\"]\nicon_size = 64\nmagnification = 1.0\nhide = \"never\"\noutputs = [\"DP-1\"]\nlauncher_button = false",
    );
    assert_eq!(
        c.dock.pinned,
        ["foot", "org.mozilla.firefox"],
        "a written .desktop is dropped"
    );
    assert_eq!((c.dock.icon_size, c.dock.magnification), (64, 1.0));
    assert_eq!(c.dock.hide, DockHide::Never);
    assert_eq!(c.dock.outputs, BarOutputs::Named(vec!["DP-1".into()]));
    assert!(!c.dock.launcher_button);
    assert_eq!(good("[dock]\nhide = \"always\"").dock.hide, DockHide::Always);
    bad("[dock]\nicon_size = 8", 2, "icon_size must be between 24 and 128");
    bad(
        "[dock]\nmagnification = 3",
        2,
        "magnification must be between 1 and 2.5",
    );
    bad(
        "[dock]\nmagnification = 0.5",
        2,
        "magnification must be between 1 and 2.5",
    );
    bad("[dock]\nhide = \"sometimes\"", 2, "unknown variant");
    bad("[dock]\npinned = [\"foot\", \"foot.desktop\"]", 2, "more than once");
    bad("[dock]\npinned = [\"\"]", 2, "empty name");
    bad("[dock]\npinned = [\"/usr/bin/foot\"]", 2, "desktop file ids");
    bad("[dock]\npinned = [\"foot --server\"]", 2, "desktop file ids");
    bad("[dock]\noutputs = []", 2, "must not be an empty list");
    bad("[dock]\nsize = 3", 2, "unknown field `size`");
}

#[test]
fn a_file_from_before_the_dock_loads() {
    let c = good("version = 1\n[bar]\nheight = 48\n[launcher]\nterminal = [\"foot\"]\n");
    assert_eq!(c.dock, DockConfig::default());
    assert_eq!(c.bar.height, 32);
}

#[test]
fn a_version_1_file_is_read_as_it_was_meant() {
    // 0.2.4's defaults written out: the bar's whole height 40, the dock's 48 at 1.6.
    let old = "version = 1\n[bar]\nheight = 40\n[dock]\nicon_size = 48\nmagnification = 1.6\n";
    let c = good(old);
    assert_eq!(c.version, SHELL_VERSION);
    assert_eq!((c.bar.height, c.dock.icon_size, c.dock.magnification), (30, 44, 1.4));
    assert_eq!(c.notices.len(), 3, "{:?}", c.notices);
    let n = &c.notices[0];
    assert!(n.starts_with("[bar] height = 40: a file of version 1"), "{n}");
    assert!(
        n.contains("the bar's whole height (40 px)") && n.contains("the new default, 30 (a 46 px bar)"),
        "{n}"
    );
    assert!(
        c.notices[1].contains("icon_size = 48") && c.notices[2].contains("magnification = 1.6"),
        "{:?}",
        c.notices
    );
    // Another height keeps the bar as tall as it was (the islands 16 px lower, at least 16).
    let c = good("version = 1\n[bar]\nheight = 50\n");
    assert_eq!(c.bar.height, 34);
    assert!(
        c.notices[0].contains("read as 34, so the bar is 50 px tall as before"),
        "{:?}",
        c.notices
    );
    assert_eq!(good("version = 1\n[bar]\nheight = 20\n").bar.height, 16);
    // A dock the person chose is kept.
    let c = good("version = 1\n[dock]\nicon_size = 64\nmagnification = 2.0\n");
    assert_eq!((c.dock.icon_size, c.dock.magnification, c.notices.len()), (64, 2.0, 0));
    // Version 2, or no version: as written, no note.
    for src in [
        "version = 2\n[bar]\nheight = 40\n[dock]\nicon_size = 48\n",
        "[bar]\nheight = 40\n[dock]\nicon_size = 48\n",
    ] {
        let c = good(src);
        assert_eq!((c.bar.height, c.dock.icon_size), (40, 48), "{src}");
        assert!(c.notices.is_empty(), "{src}: {:?}", c.notices);
    }
    // An error in a version-1 file is said at its own line (nothing is rewritten).
    bad(
        "version = 1\n\n[bar]\nheight = 40\nposition = \"left\"\n",
        5,
        "unknown variant",
    );
    // The pure readings, as Settings applies them to the text.
    let t: toml::Table = old.parse().unwrap();
    let r = victi_config::schema::shell::version_1_readings(&t);
    assert_eq!(
        r.iter().map(|r| (r.table, r.key)).collect::<Vec<_>>(),
        [("bar", "height"), ("dock", "icon_size"), ("dock", "magnification")]
    );
    assert_eq!(r[0].value, toml::Value::Integer(30));
}

#[test]
fn component_rules() {
    assert!(good("[components]").components.is_empty());
    let c = good("[components]\nmy-widget_2 = { scene = \"a.scn\" }");
    assert_eq!(c.components["my-widget_2"].scene, "a.scn");
    assert_eq!(c.components.keys().next().unwrap().as_str(), "my-widget_2");
    bad(
        "[components]\n\"bad name\" = { scene = \"a\" }",
        2,
        "a component name has letters, digits",
    );
    bad(
        "[components]\n\"\" = { scene = \"a\" }",
        2,
        "a component name has letters",
    );
    bad("[components]\nw = { enabled = true }", 2, "missing field `scene`");
    bad("[components]\nw = { scene = \"\" }", 2, "scene must not be empty");
    bad("[components]\nw = { scene = 3 }", 2, "invalid type");
    bad(
        "[components]\nw = { enabled = \"yes\", scene = \"a\" }",
        2,
        "invalid type",
    );
    bad("[components]\nw = \"a.scn\"", 2, "invalid type");
}

#[test]
fn version_rules() {
    bad("version = 3", 1, "only versions up to 2 are supported; update VictiDE");
    bad("version = 0", 1, "no migration from version 0");
    assert_eq!(good("version = 2").version, 2);
    assert_eq!(good("version = 1").version, 2);
}

#[test]
fn serialised_values_round_trip() {
    let d = ShellConfig::default();
    let text = toml::to_string(&d).unwrap();
    assert_eq!(good(&text), d);
    let c = load_file::<ShellConfig>(&file("good-shell.toml")).unwrap();
    let text = toml::to_string(&c).unwrap();
    assert_eq!(good(&text), c, "{text}");
}

#[test]
fn lock_rules() {
    assert_eq!(good("[lock]").lock, LockConfig::default());
    let c = good("[lock]\nidle_after = 60\nlock_before_sleep = false");
    assert_eq!(c.lock.idle_after, 60);
    assert_eq!(c.lock.idle_timeout(), Some(std::time::Duration::from_secs(60)));
    assert!(!c.lock.lock_before_sleep);
    assert_eq!(c.lock.pam_service, "victi-lock", "unset key keeps its default");

    good("[lock]\nidle_after = 0");
    good("[lock]\nidle_after = 86400");
    bad(
        "[lock]\nidle_after = -1",
        2,
        "idle_after must be between 0 and 86400, found -1",
    );
    bad(
        "[lock]\nidle_after = 86401",
        2,
        "idle_after must be between 0 and 86400, found 86401",
    );
    bad("[lock]\nidle_after = 1.5", 2, "invalid type");
    bad("[lock]\nidle_after = \"5m\"", 2, "invalid type");

    bad("[lock]\nlock_before_sleep = \"yes\"", 2, "invalid type");

    let c = good("[lock]\nkeep_warm = 0");
    assert_eq!(c.lock.keep_warm_for(), std::time::Duration::ZERO);
    good("[lock]\nkeep_warm = 3600");
    let c = good("[lock]\nmonitors_off_after = 0");
    assert_eq!(c.lock.monitors_off_timeout(), None, "0 never powers them off");
    let c = good("[lock]\nmonitors_off_after = 30");
    assert_eq!(c.lock.monitors_off_timeout(), Some(std::time::Duration::from_secs(30)));
    good("[lock]\nmonitors_off_after = 86400");
    bad(
        "[lock]\nmonitors_off_after = 86401",
        2,
        "monitors_off_after must be between 0 and 86400, found 86401",
    );
    bad("[lock]\nmonitors_off_after = \"10m\"", 2, "invalid type");
    bad(
        "[lock]\nkeep_warm = 3601",
        2,
        "keep_warm must be between 0 and 3600, found 3601",
    );
    bad("[lock]\nkeep_warm = true", 2, "invalid type");

    let c = good("[lock]\nfollow_look = false\nmedia_title = true");
    assert!(!c.lock.follow_look && c.lock.media_title);
    bad("[lock]\nfollow_look = \"yes\"", 2, "invalid type");
}

#[test]
fn pam_service_rules() {
    for s in [
        "victi-lock",
        "login",
        "system-local-login",
        "vlock",
        "my_lock.2",
        "sddm-greeter",
    ] {
        assert_eq!(good(&format!("[lock]\npam_service = \"{s}\"")).lock.pam_service, s);
    }
    bad("[lock]\npam_service = \"\"", 2, "pam_service must not be empty");
    bad("[lock]\npam_service = \"  \"", 2, "pam_service must not be empty");
    for s in [
        "/etc/pam.d/login",
        "../login",
        ".hidden",
        "..",
        "victi lock",
        "victi\\tlock",
        "lock/x",
        "lockä",
    ] {
        bad(
            &format!("[lock]\npam_service = \"{s}\""),
            2,
            "pam_service is the name of a file in /etc/pam.d: letters, digits",
        );
    }
    let long = "a".repeat(256);
    bad(
        &format!("[lock]\npam_service = \"{long}\""),
        2,
        "pam_service is the name of a file",
    );
    good(&format!("[lock]\npam_service = \"{}\"", "a".repeat(255)));
    bad("[lock]\npam_service = 3", 2, "invalid type");
}

#[test]
fn do_not_disturb_is_a_notifications_key() {
    assert!(
        good("[notifications]\ndo_not_disturb = true\n")
            .notifications
            .do_not_disturb
    );
    assert!(!good("[notifications]\ntimeout_ms = 0\n").notifications.do_not_disturb);
    assert!(load("[notifications]\ndo_not_disturb = \"yes\"\n").is_err());
    assert!(load("[notifications]\ndo-not-disturb = true\n").is_err());
}

#[test]
fn a_module_moved_to_another_side_needs_that_side_set_too() {
    // The default bar has `tray` on the right: the file keeps it there.
    let e = load("[bar]\nmodules_left = [\"tray\"]\n").unwrap_err();
    assert!(e.message.contains("also in a side this file does not set"), "{e}");
    let c = good("[bar]\nmodules_left = [\"tray\"]\nmodules_right = []\n");
    assert_eq!(c.bar.modules_left, [BarModule::Tray]);
    assert_eq!(c.bar.modules_center, [BarModule::Clock]);
}

#[test]
fn files_of_the_launcher() {
    let c = ShellConfig::default().launcher.files;
    assert!(c.enabled, "on by default");
    assert!(c.user_folders && c.folders.is_empty(), "the user folders");
    assert_eq!(c.home_depth, 2);
    assert!(!c.hidden && !c.locate);
    assert_eq!(c.max_files, 500_000);
    assert!(c.exclude.iter().any(|p| p == "node_modules") && c.exclude.iter().any(|p| p == "*.pyc"));
    let c = good(
        "[launcher.files]\nenabled = false\nuser_folders = false\nfolders = [\"~\", \"~/Work\", \"/data/photos\"]\nhome_depth = 0\n\
         exclude = [\"*.log\"]\nhidden = true\nmax_files = 1000\nlocate = true\n",
    )
    .launcher
    .files;
    assert!(!c.enabled && !c.user_folders && c.hidden && c.locate);
    assert_eq!(c.folders, ["~", "~/Work", "/data/photos"]);
    assert_eq!((c.home_depth, c.max_files), (0, 1000));
    assert_eq!(c.exclude, ["*.log"], "a list written replaces the default one");
    // The rest of [launcher] keeps its defaults.
    assert!(good("[launcher.files]\nhidden = true\n").launcher.enabled);
    bad("[launcher.files]\nfolders = [\"Documents\"]", 2, "is not a full path");
    bad("[launcher.files]\nfolders = [\"~user/x\"]", 2, "is not a full path");
    bad("[launcher.files]\nexclude = [\" \"]", 2, "a pattern cannot be empty");
    bad(
        "[launcher.files]\nhome_depth = 9",
        2,
        "home_depth must be between 0 and 8",
    );
    bad("[launcher.files]\nmax_files = 10", 2, "max_files must be between 1000");
    bad("[launcher.files]\ncontent = true", 2, "unknown field `content`");
}
