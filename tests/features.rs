//! The wallpaper, on-screen display, session menu, screenshot, clipboard and
//! player tables of `shell.toml`, `[shell] host`, and the names `[components]` may not take.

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
fn defaults_are_the_shells_built_in_values() {
    let c = ShellConfig::default();
    let w = &c.wallpaper;
    assert!(w.enabled && !w.span && w.login_screen && w.outputs.is_empty());
    assert_eq!((w.mode, w.fit), (WallpaperMode::Default, WallpaperFit::Cover));
    assert_eq!(
        (w.path.as_str(), w.color, w.background),
        ("", Color::rgb(0x1e, 0x21, 0x27), None)
    );
    assert_eq!(
        c.osd,
        OsdConfig {
            enabled: true,
            timeout_ms: 1600,
            step: 5
        }
    );
    assert_eq!(c.session.countdown, 10);
    assert_eq!(c.session.lock_command, ["victi-lock"]);
    assert_eq!(c.session.actions, SessionAction::ALL);
    assert!(c.session.enabled);
    assert_eq!(c.screenshot.folder, "");
    assert_eq!(c.screenshot.file_name, "Screenshot_%Y-%m-%d_%H-%M-%S.png");
    assert!(c.screenshot.enabled && c.screenshot.copy && c.screenshot.notify);
    assert_eq!(
        c.clipboard,
        ClipboardConfig {
            enabled: true,
            max_entries: 50,
            max_bytes: 64 * 1024 * 1024,
            clear_on_lock: true,
            keep_pictures: true
        }
    );
    assert!(c.shell.host);
    // The player runs; lyrics, which ask lrclib.net, are off until turned on.
    assert_eq!(
        c.player,
        PlayerConfig {
            enabled: true,
            lyrics: false,
            spectrum: true,
            bands: 24
        }
    );
    assert!(c.polkit.agent);
    assert!(c.network.agent);
    assert!(c.bluetooth.agent);
    assert_eq!(
        c.updates,
        UpdatesConfig {
            check: false,
            interval: 6,
            command: vec!["checkupdates".into()],
            aur_command: vec![],
            action: [
                "victi-shell",
                "terminal",
                "--",
                "victi-shell",
                "hold",
                "--",
                "sudo",
                "pacman",
                "-Syu"
            ]
            .map(String::from)
            .to_vec(),
        }
    );
}

#[test]
fn empty_tables_are_the_defaults() {
    let c = good(
        "[wallpaper]\n[osd]\n[session]\n[screenshot]\n[clipboard]\n[player]\n[night_light]\n[shell]\n[polkit]\n[network]\n[bluetooth]\n[updates]\n[welcome]\n",
    );
    assert_eq!(c, ShellConfig::default());
}

#[test]
fn a_full_file_loads_and_round_trips() {
    let c = load_file::<ShellConfig>(&file("good-shell-features.toml")).unwrap();
    let w = &c.wallpaper;
    assert_eq!(
        (w.mode, w.fit, w.span),
        (WallpaperMode::Picture, WallpaperFit::Contain, true)
    );
    assert_eq!(w.path, "~/Pictures/wall.jpg");
    assert_eq!(w.background, Some(Color::rgb(0x10, 0x20, 0x30)));
    assert!(w.enabled, "unset key keeps its default");
    assert!(!w.login_screen);
    assert_eq!(w.outputs.len(), 2);
    let dp = &w.outputs["DP-1"];
    assert_eq!(
        (dp.mode, dp.color),
        (WallpaperMode::Color, Color::rgb(0x33, 0x66, 0x99))
    );
    assert_eq!(
        dp.fit,
        WallpaperFit::Cover,
        "an output's keys take the defaults, not [wallpaper]'s"
    );
    let hdmi = &w.outputs["HDMI-A-1"];
    assert_eq!((hdmi.mode, hdmi.fit), (WallpaperMode::Picture, WallpaperFit::Tile));
    assert_eq!((c.osd.timeout_ms, c.osd.step, c.osd.enabled), (2500, 10, true));
    assert_eq!(c.session.countdown, 20);
    assert_eq!(c.session.lock_command, ["loginctl", "lock-session"]);
    assert_eq!(
        c.session.actions,
        [SessionAction::Lock, SessionAction::Suspend, SessionAction::Poweroff]
    );
    assert!(c.session.offers(SessionAction::Suspend) && !c.session.offers(SessionAction::Reboot));
    assert_eq!(c.screenshot.folder, "~/Shots");
    assert_eq!(c.screenshot.file_name, "shot-%F-%H%M%S.png");
    assert!(!c.screenshot.copy && !c.screenshot.notify);
    assert_eq!(
        (c.clipboard.max_entries, c.clipboard.max_bytes),
        (100, 10 * 1024 * 1024)
    );
    assert!(!c.clipboard.clear_on_lock && !c.clipboard.keep_pictures);
    assert!(!c.shell.host);
    assert!(!c.network.agent && c.bluetooth.agent);
    assert!(c.updates.check);
    assert_eq!(c.updates.interval, 12);
    assert_eq!(c.updates.aur_command, ["paru", "-Qua"]);
    let n = &c.night_light;
    assert!(n.enabled);
    assert_eq!(
        (n.temperature, n.schedule, n.transition),
        (3400, NightLightSchedule::Times, 45)
    );
    assert_eq!(
        (n.from.to_string(), n.to.to_string()),
        ("22:30".to_owned(), "06:45".to_owned())
    );
    let text = toml::to_string(&c).unwrap();
    assert_eq!(good(&text), c, "{text}");
    let d = ShellConfig::default();
    assert_eq!(good(&toml::to_string(&d).unwrap()), d);
}

#[test]
fn the_choice_of_an_output() {
    let c = load_file::<ShellConfig>(&file("good-shell-features.toml")).unwrap();
    assert_eq!(c.wallpaper.choice_for("DP-1").mode, WallpaperMode::Color);
    assert_eq!(c.wallpaper.choice_for("eDP-1"), c.wallpaper.choice());
    assert_eq!(c.wallpaper.choice().path, "~/Pictures/wall.jpg");
}

#[test]
fn unknown_keys_are_errors_in_every_new_table() {
    bad("[wallpaper]\nkind = \"color\"", 2, "unknown field `kind`");
    bad("[wallpaper.outputs.DP-1]\nspan = true", 2, "unknown field `span`");
    bad(
        "[wallpaper.outputs.DP-1]\nlogin_screen = false",
        2,
        "unknown field `login_screen`",
    );
    bad("[wallpaper]\nlogin_screen = \"no\"", 2, "invalid type");
    bad(
        "[wallpaper.outputs.DP-1]\nenabled = false",
        2,
        "unknown field `enabled`",
    );
    bad("[osd]\nposition = \"top\"", 2, "unknown field `position`");
    bad("[session]\nconfirm = 5", 2, "unknown field `confirm`");
    bad("[screenshot]\ndirectory = \"x\"", 2, "unknown field `directory`");
    bad("[clipboard]\npersist = true", 2, "unknown field `persist`");
    bad("[shell]\nprivate = []", 2, "unknown field `private`");
    bad("[night_light]\nlatitude = 52.0", 2, "unknown field `latitude`");
    bad("[polkit]\nenabled = false", 2, "unknown field `enabled`");
}

/// Upgrades: a file that does not say `mode` gets the shipped picture; one
/// that says `generated` (a copy of an earlier default file, or a choice)
/// keeps the gradient. The default picture needs no path.
#[test]
fn a_file_without_a_wallpaper_mode_gets_the_shipped_picture() {
    for src in ["", "version = 1\n", "[wallpaper]\n", "[wallpaper]\nfit = \"contain\"\n"] {
        let w = good(src).wallpaper;
        assert_eq!(w.mode, WallpaperMode::Default, "{src:?}");
        assert_eq!(w.path, "", "{src:?}: no path is written for it");
    }
    let w = good("[wallpaper]\nmode = \"generated\"\n").wallpaper;
    assert_eq!(w.mode, WallpaperMode::Generated, "an explicit gradient stays");
    // An output's own table without `mode` takes the default too.
    let w = good("[wallpaper]\nmode = \"generated\"\n[wallpaper.outputs.DP-1]\nfit = \"center\"\n").wallpaper;
    assert_eq!(w.choice_for("DP-1").mode, WallpaperMode::Default);
    assert_eq!(w.choice_for("HDMI-A-1").mode, WallpaperMode::Generated);
    // `path` with the default picture is allowed and not used.
    assert_eq!(
        good("[wallpaper]\nmode = \"default\"\npath = \"~/a.png\"\n")
            .wallpaper
            .mode,
        WallpaperMode::Default
    );
    // The default file says it in words: mode = "default", no path.
    let text = ShellConfig::DEFAULTS_TOML;
    assert!(text.contains("\nmode = \"default\"\n"));
    assert!(
        !text.lines().any(|l| !l.starts_with('#') && l.contains("/share/")),
        "no installed path as a value"
    );
}

#[test]
fn wallpaper_values() {
    for (s, m) in [
        ("default", WallpaperMode::Default),
        ("generated", WallpaperMode::Generated),
        ("picture", WallpaperMode::Picture),
        ("color", WallpaperMode::Color),
    ] {
        let extra = if s == "picture" { "\npath = \"/a.png\"" } else { "" };
        assert_eq!(good(&format!("[wallpaper]\nmode = \"{s}\"{extra}")).wallpaper.mode, m);
    }
    bad("[wallpaper]\nmode = \"colour\"", 2, "unknown variant `colour`");
    bad("[wallpaper]\nmode = \"Picture\"", 2, "unknown variant `Picture`");
    for (s, f) in [
        ("cover", WallpaperFit::Cover),
        ("contain", WallpaperFit::Contain),
        ("center", WallpaperFit::Center),
        ("tile", WallpaperFit::Tile),
    ] {
        assert_eq!(good(&format!("[wallpaper]\nfit = \"{s}\"")).wallpaper.fit, f);
    }
    bad("[wallpaper]\nfit = \"fill\"", 2, "unknown variant `fill`");
    bad(
        "[wallpaper.outputs.DP-1]\nfit = \"stretch\"",
        2,
        "unknown variant `stretch`",
    );
    bad("[wallpaper]\ncolor = \"red\"", 2, "expected a colour like \"#rrggbb\"");
    bad("[wallpaper]\ncolor = \"\"", 2, "expected a colour like \"#rrggbb\"");
    bad(
        "[wallpaper]\nbackground = \"#12345\"",
        2,
        "expected a colour like \"#rrggbb\"",
    );
    assert_eq!(good("[wallpaper]\nbackground = \"\"").wallpaper.background, None);
    assert_eq!(
        good("[wallpaper]\nbackground = \"#000000\"").wallpaper.background,
        Some(Color::rgb(0, 0, 0))
    );
    bad("[wallpaper]\nspan = \"yes\"", 2, "invalid type");
    bad("[wallpaper]\nenabled = 1", 2, "invalid type");
    bad("[wallpaper]\npath = 3", 2, "invalid type");
}

#[test]
fn a_picture_needs_a_path_but_the_path_is_not_looked_at() {
    // The file is the shell's to find, when it shows it.
    let c = good("[wallpaper]\nmode = \"picture\"\npath = \"/no/such/picture.png\"");
    assert_eq!(c.wallpaper.path, "/no/such/picture.png");
    good("[wallpaper]\nmode = \"picture\"\npath = \"relative/too.png\"");
    good("[wallpaper]\npath = \"\"");
    bad(
        "[wallpaper]\nmode = \"picture\"",
        1,
        "wallpaper: mode = \"picture\" needs a path",
    );
    bad("[wallpaper]\nmode = \"picture\"\npath = \"  \"", 1, "needs a path");
    bad(
        "[wallpaper]\nmode = \"color\"\n\n[wallpaper.outputs.DP-1]\nmode = \"picture\"",
        4,
        "output \"DP-1\" has mode = \"picture\" and needs a path",
    );
    bad(
        "[wallpaper]\n\n[wallpaper.outputs.\"HDMI-A-1\"]\nmode = \"picture\"",
        3,
        "output \"HDMI-A-1\" has mode",
    );
    bad(
        "[wallpaper.outputs]\nDP-1 = { mode = \"picture\" }",
        2,
        "output \"DP-1\" has mode",
    );
    bad(
        "[wallpaper.outputs.\"\"]\nmode = \"color\"",
        1,
        "an output needs a name",
    );
}

#[test]
fn the_file_reports_the_line_of_a_picture_without_a_path() {
    let e = load_file::<ShellConfig>(&file("bad-shell-wallpaper-picture.toml")).unwrap_err();
    assert_eq!(e.line, Some(6), "{e}");
    assert!(e.message.contains("output \"DP-1\""), "{e}");
    assert!(e.to_string().contains("bad-shell-wallpaper-picture.toml:6:"), "{e}");
}

#[test]
fn osd_ranges() {
    good("[osd]\ntimeout_ms = 100");
    good("[osd]\ntimeout_ms = 60000");
    bad(
        "[osd]\ntimeout_ms = 99",
        2,
        "timeout_ms must be between 100 and 60000, found 99",
    );
    bad(
        "[osd]\ntimeout_ms = 60001",
        2,
        "timeout_ms must be between 100 and 60000",
    );
    bad("[osd]\ntimeout_ms = -5", 2, "timeout_ms must be between");
    bad("[osd]\ntimeout_ms = 1.5", 2, "invalid type");
    good("[osd]\nstep = 1");
    good("[osd]\nstep = 25");
    bad("[osd]\nstep = 0", 2, "step must be between 1 and 25, found 0");
    bad("[osd]\nstep = 26", 2, "step must be between 1 and 25");
    bad("[osd]\nenabled = \"yes\"", 2, "invalid type");
}

#[test]
fn session_rules() {
    good("[session]\ncountdown = 1");
    good("[session]\ncountdown = 300");
    bad(
        "[session]\ncountdown = 0",
        2,
        "countdown must be between 1 and 300, found 0",
    );
    bad("[session]\ncountdown = 301", 2, "countdown must be between 1 and 300");
    bad("[session]\ncountdown = \"10\"", 2, "invalid type");
    assert_eq!(
        good("[session]\nlock_command = [\"swaylock\", \"-f\"]")
            .session
            .lock_command,
        ["swaylock", "-f"]
    );
    bad(
        "[session]\nlock_command = []",
        2,
        "lock_command needs a non-empty command",
    );
    bad(
        "[session]\nlock_command = [\" \"]",
        2,
        "lock_command needs a non-empty command",
    );
    bad("[session]\nlock_command = \"victi-lock\"", 2, "invalid type");
    for a in SessionAction::ALL {
        let c = good(&format!("[session]\nactions = [\"{a}\"]"));
        assert_eq!(c.session.actions, [a]);
        assert_eq!(a.name().parse::<SessionAction>().unwrap(), a);
    }
    bad(
        "[session]\nactions = [\"sleep\"]",
        2,
        "unknown session action \"sleep\" (known: lock, logout, suspend, hibernate, reboot, poweroff)",
    );
    bad(
        "[session]\nactions = [\"restart\"]",
        2,
        "unknown session action \"restart\"",
    );
    bad(
        "[session]\nactions = [\"lock\", \"lock\"]",
        2,
        "\"lock\" is listed more than once",
    );
    bad("[session]\nactions = []", 2, "actions must not be an empty list");
    bad("[session]\nactions = \"lock\"", 2, "invalid type");
}

#[test]
fn screenshot_rules() {
    assert_eq!(
        good("[screenshot]\nfolder = \"/srv/shots\"").screenshot.folder,
        "/srv/shots"
    );
    // Not looked at: the shell creates it, or says it cannot.
    good("[screenshot]\nfolder = \"/no/such/place\"");
    bad("[screenshot]\nfolder = 4", 2, "invalid type");
    for n in ["a.png", "%Y%m%d-%H%M%S.PNG", "shot_%F_%T.png", "100%%.png", "%-d.png"] {
        assert_eq!(
            good(&format!("[screenshot]\nfile_name = \"{n}\"")).screenshot.file_name,
            n
        );
    }
    bad("[screenshot]\nfile_name = \"\"", 2, "file_name must not be empty");
    bad(
        "[screenshot]\nfile_name = \"%Q.png\"",
        2,
        "file_name has an unknown conversion \"%Q\"",
    );
    bad(
        "[screenshot]\nfile_name = \"x%\"",
        2,
        "file_name ends with a lone \"%\"",
    );
    bad("[screenshot]\nfile_name = \"a/b.png\"", 2, "a file name, not a path");
    bad(
        "[screenshot]\nfile_name = \"%Y.jpg\"",
        2,
        "file_name must end in \".png\"",
    );
    bad("[screenshot]\nfile_name = \"shot\"", 2, "must end in \".png\"");
    bad("[screenshot]\ncopy = \"yes\"", 2, "invalid type");
    bad("[screenshot]\nnotify = 1", 2, "invalid type");
    bad("[screenshot]\nenabled = 1", 2, "invalid type");
}

#[test]
fn clipboard_ranges() {
    good("[clipboard]\nmax_entries = 1");
    good("[clipboard]\nmax_entries = 1000");
    bad(
        "[clipboard]\nmax_entries = 0",
        2,
        "max_entries must be between 1 and 1000, found 0",
    );
    bad(
        "[clipboard]\nmax_entries = 1001",
        2,
        "max_entries must be between 1 and 1000",
    );
    good("[clipboard]\nmax_bytes = 1048576");
    good("[clipboard]\nmax_bytes = 1073741824");
    bad(
        "[clipboard]\nmax_bytes = 1048575",
        2,
        "max_bytes must be between 1048576 and 1073741824, found 1048575",
    );
    bad("[clipboard]\nmax_bytes = 1073741825", 2, "max_bytes must be between");
    bad("[clipboard]\nmax_bytes = 5000000000", 2, "max_bytes must be between");
    bad("[clipboard]\nclear_on_lock = \"yes\"", 2, "invalid type");
    bad("[clipboard]\nkeep_pictures = 0", 2, "invalid type");
    bad("[clipboard]\nenabled = \"on\"", 2, "invalid type");
    let e = load_file::<ShellConfig>(&file("bad-shell-clipboard-bytes.toml")).unwrap_err();
    assert_eq!(e.line, Some(5), "{e}");
    assert!(e.to_string().contains("bad-shell-clipboard-bytes.toml:5:"), "{e}");
}

#[test]
fn night_light_defaults_and_ranges() {
    let n = ShellConfig::default().night_light;
    assert!(!n.enabled);
    assert_eq!(
        (n.temperature, n.schedule, n.transition),
        (4000, NightLightSchedule::Times, 20)
    );
    assert_eq!(
        (n.from, n.to),
        (TimeOfDay::new(21, 0).unwrap(), TimeOfDay::new(7, 0).unwrap())
    );
    assert_eq!(n.from.minutes(), 21 * 60);
    assert_eq!(NIGHT_LIGHT_KELVIN, (2500, 6500));
    good("[night_light]\ntemperature = 2500");
    good("[night_light]\ntemperature = 6500");
    bad(
        "[night_light]\ntemperature = 2499",
        2,
        "temperature must be between 2500 and 6500, found 2499",
    );
    bad("[night_light]\ntemperature = 10000", 2, "temperature must be between");
    bad("[night_light]\ntemperature = 4000.5", 2, "invalid type");
    good("[night_light]\ntransition = 0");
    good("[night_light]\ntransition = 120");
    bad(
        "[night_light]\ntransition = 121",
        2,
        "transition must be between 0 and 120",
    );
    bad("[night_light]\nschedule = \"sunset\"", 2, "unknown variant `sunset`");
    assert_eq!(
        good("[night_light]\nschedule = \"manual\"").night_light.schedule,
        NightLightSchedule::Manual
    );
    bad("[night_light]\nenabled = \"yes\"", 2, "invalid type");
}

#[test]
fn night_light_times_of_day() {
    for (text, h, m) in [("00:00", 0, 0), ("23:59", 23, 59), ("7:05", 7, 5), ("07:05", 7, 5)] {
        let c = good(&format!("[night_light]\nfrom = \"{text}\""));
        assert_eq!(c.night_light.from, TimeOfDay::new(h, m).unwrap(), "{text}");
    }
    for text in [
        "24:00", "12:60", "12", "12:5", "1200", "-1:00", "12:00:00", "", " 9:00", "123:00", "ab:cd",
    ] {
        bad(
            &format!("[night_light]\nto = \"{text}\""),
            2,
            "a time of day is \"HH:MM\" from \"00:00\" to \"23:59\"",
        );
    }
    bad("[night_light]\nfrom = 2100", 2, "invalid type");
    assert_eq!(TimeOfDay::new(24, 0), None);
    assert_eq!(TimeOfDay::new(9, 5).unwrap().to_string(), "09:05");
}

#[test]
fn night_light_from_and_to_differ_on_a_schedule() {
    bad(
        "[night_light]\nfrom = \"20:00\"\nto = \"20:00\"",
        1,
        "night_light: from and to are both \"20:00\"; they must differ",
    );
    // Without a schedule they are not used.
    good("[night_light]\nschedule = \"manual\"\nfrom = \"20:00\"\nto = \"20:00\"");
}

#[test]
fn the_player() {
    let c = good("[player]\nlyrics = true\nspectrum = false\nbands = 8");
    assert!(c.player.enabled && c.player.lyrics && !c.player.spectrum);
    assert_eq!(c.player.bands, 8);
    good("[player]\nbands = 48");
    assert!(!good("[player]\nenabled = false").player.enabled);
    bad("[player]\nbands = 7", 2, "bands must be between");
    bad("[player]\nbands = 49", 2, "bands must be between");
    bad("[player]\nlyrics = \"yes\"", 2, "invalid type");
    bad(
        "[player]\nlyrics_url = \"https://example.com\"",
        2,
        "unknown field `lyrics_url`",
    );
}

#[test]
fn shell_host() {
    assert!(good("[shell]").shell.host);
    assert!(!good("[shell]\nhost = false").shell.host);
    bad("[shell]\nhost = \"off\"", 2, "invalid type");
}

#[test]
fn welcome_tour() {
    assert!(good("").welcome.show, "shown by default");
    assert!(good("[welcome]").welcome.show);
    assert!(!good("[welcome]\nshow = false").welcome.show);
    bad("[welcome]\nshow = \"no\"", 2, "invalid type");
    bad("[welcome]\nonce = true", 2, "unknown field `once`");
    // Turning the tour off is the table's, not a component's.
    bad(
        "[components]\nwelcome = { scene = \"w.scn\" }",
        2,
        "[welcome] show = false",
    );
}

#[test]
fn polkit_agent() {
    assert!(good("[polkit]").polkit.agent);
    assert!(!good("[polkit]\nagent = false").polkit.agent);
    bad("[polkit]\nagent = \"no\"", 2, "invalid type");
    // Turning the agent off is the table's, not a component's.
    bad(
        "[components]\npolkit = { enabled = false, scene = \"p.scn\" }",
        2,
        "[polkit] agent = false",
    );
}

#[test]
fn network_and_bluetooth_agents() {
    let c = good("[network]\nagent = false\n[bluetooth]\nagent = false");
    assert!(!c.network.agent && !c.bluetooth.agent);
    assert!(good("[network]").network.agent);
    assert!(good("[bluetooth]").bluetooth.agent);
    bad("[network]\nagent = 1", 2, "invalid type");
    bad("[bluetooth]\nenabled = true", 2, "unknown field `enabled`");
    // The dialog is turned off by its tables, not as a component.
    bad(
        "[components]\nnetagent = { enabled = false, scene = \"n.scn\" }",
        2,
        "[network] agent = false and [bluetooth] agent = false",
    );
}

#[test]
fn updates() {
    let c = good(
        "[updates]\ncheck = true\ninterval = 1\ncommand = [\"fake-check\", \"--all\"]\naur_command = [\"paru\", \"-Qua\"]\naction = [\"foot\", \"-e\", \"sudo\", \"pacman\", \"-Syu\"]",
    );
    assert!(c.updates.check);
    assert_eq!(c.updates.interval, 1);
    assert_eq!(c.updates.command, ["fake-check", "--all"]);
    assert_eq!(c.updates.aur_command, ["paru", "-Qua"]);
    assert_eq!(c.updates.action, ["foot", "-e", "sudo", "pacman", "-Syu"]);
    assert_eq!(good("[updates]\ninterval = 168").updates.interval, 168);
    bad("[updates]\ninterval = 0", 2, "interval");
    bad("[updates]\ninterval = 169", 2, "interval");
    bad("[updates]\ncommand = []", 2, "command needs a non-empty command");
    bad("[updates]\ncommand = [\"\"]", 2, "command needs a non-empty command");
    bad("[updates]\naction = []", 2, "action needs a non-empty command");
    bad("[updates]\ncheck = \"yes\"", 2, "invalid type");
    bad("[updates]\nnotify = true", 2, "unknown field `notify`");
}

#[test]
fn the_names_of_the_built_in_features_are_not_components() {
    for name in BUILTIN_COMPONENTS {
        let e = load(&format!("[components]\n{name} = {{ scene = \"a.scn\" }}")).expect_err(name);
        assert_eq!(e.line, Some(2), "{e}");
        assert!(e.message.contains(&format!("\"{name}\" is a built-in feature")), "{e}");
    }
    bad(
        "[components]\nw = { scene = \"a.scn\" }\nosd = { scene = \"b.scn\" }",
        3,
        "to turn it off use [osd] enabled = false",
    );
    bad(
        "[components]\nhost = { enabled = false, scene = \"h\" }",
        2,
        "[shell] host = false",
    );
    good("[components]\nosd2 = { scene = \"a.scn\" }\nmy-session = { scene = \"b.scn\" }");
    let e = load_file::<ShellConfig>(&file("bad-shell-component-builtin.toml")).unwrap_err();
    assert_eq!(e.line, Some(4), "{e}");
}

#[test]
fn the_features_do_not_disturb_the_rest() {
    let c = good("[osd]\nstep = 2\n\n[bar]\nheight = 50");
    assert_eq!(c.bar.height, 50);
    assert_eq!(c.osd.step, 2);
    assert_eq!(c.notifications, NotificationsConfig::default());
}
