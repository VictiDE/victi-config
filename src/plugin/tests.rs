use std::path::Path;

use super::manifest::{host_allowed, valid_host};
use super::scan::{check_luau, is_colour};
use super::*;

pub const WEATHER: &str = r#"
[plugin]
id = "weather"
name = "Weather"
version = "1.0.0"
kind = "shell"
icon = "cloud-sun"

[requires]
api = 1
victide = ">=0.3.0"

[shell]
main = "main.luau"
provides = ["indicator", "applet"]
timer = 900

[permissions]
network = ["api.open-meteo.com", "*.open-meteo.com"]

[permissions.why]
network = "the forecast"

[options.location]
kind = "text"
label = "Place"
default = ""
"#;

fn parse_err(text: &str) -> String {
    Manifest::parse(text).unwrap_err()
}

fn with(base: &str, from: &str, to: &str) -> String {
    assert!(base.contains(from), "{from}");
    base.replacen(from, to, 1)
}

#[test]
fn a_manifest_of_each_kind_reads() {
    let m = Manifest::parse(WEATHER).unwrap();
    assert_eq!(m.plugin.kind, Kind::Shell);
    assert!(m.shell.as_ref().unwrap().provides(Provide::Applet));
    let layout = r#"
[plugin]
id = "centred-master"
name = "Centred master"
version = "1.0.0"
kind = "layout"
[requires]
api = 1
[metator]
scripts = ["layout.luau"]
"#;
    assert_eq!(Manifest::parse(layout).unwrap().plugin.kind, Kind::Layout);
    let auto = with(layout, "kind = \"layout\"", "kind = \"automation\"");
    let auto = format!("{auto}\n[permissions]\nwm = [\"control\"]\n");
    assert_eq!(Manifest::parse(&auto).unwrap().permissions.wm, vec!["control"]);
}

#[test]
fn every_manifest_refusal_says_why() {
    let cases: Vec<(String, &str)> = vec![
        (with(WEATHER, "id = \"weather\"", "id = \"Weather\""), "plugin.id"),
        (
            with(WEATHER, "version = \"1.0.0\"", "version = \"1.0\""),
            "plugin.version",
        ),
        (with(WEATHER, "icon = \"cloud-sun\"", "icon = \"sunny\""), "kit's icons"),
        (with(WEATHER, "api = 1", "api = 0"), "requires.api"),
        (
            with(WEATHER, "main = \"main.luau\"", "main = \"../main.luau\""),
            "inside the plugin",
        ),
        (
            with(WEATHER, "main = \"main.luau\"", "main = \"main.lua\""),
            "not a Luau file",
        ),
        (with(WEATHER, "timer = 900", "timer = 0.5"), "shell.timer"),
        (
            with(
                WEATHER,
                "provides = [\"indicator\", \"applet\"]",
                "provides = [\"applet\"]",
            ),
            "provide \"indicator\" too",
        ),
        (
            with(WEATHER, "provides = [\"indicator\", \"applet\"]", "provides = []"),
            "a shell plugin",
        ),
        (
            with(WEATHER, "\"api.open-meteo.com\",", "\"https://api.open-meteo.com\","),
            "not a host name",
        ),
        (
            with(WEATHER, "\"api.open-meteo.com\",", "\"*.com\","),
            "not a host name",
        ),
        (
            with(WEATHER, "\"api.open-meteo.com\",", "\"10.0.0.1\","),
            "not a host name",
        ),
        (format!("{WEATHER}\n[permissions.extra]\n"), "plugin.toml"),
        (
            with(WEATHER, "[permissions.why]\n", "[permissions.why]\nfiles = \"x\"\n"),
            "not a permission",
        ),
        (
            with(WEATHER, "[permissions]\n", "[permissions]\nrun = [\"/usr/bin/curl\"]\n"),
            "not a program's name",
        ),
        (
            with(WEATHER, "[permissions]\n", "[permissions]\nrun = [\"sh\"]\n"),
            "runs other programs",
        ),
        (
            with(WEATHER, "[permissions]\n", "[permissions]\nrun = [\"sudo\"]\n"),
            "runs other programs",
        ),
        (
            with(WEATHER, "[permissions]\n", "[permissions]\nread = [\"passwords\"]\n"),
            "not one of",
        ),
        (
            with(WEATHER, "[permissions]\n", "[permissions]\ncontrol = [\"lock\"]\n"),
            "not one of",
        ),
        (
            with(WEATHER, "[permissions]\n", "[permissions]\nwm = [\"control\"]\n"),
            "[metator] part",
        ),
        (
            with(WEATHER, "[permissions]\n", "[permissions]\nclipboard = true\n"),
            "plugin.toml",
        ),
        (
            with(WEATHER, "[plugin]\n", "[plugin]\ncolor = \"#ff0000\"\n"),
            "plugin.toml",
        ),
        (
            with(WEATHER, "kind = \"shell\"", "kind = \"automation\""),
            "shows nothing",
        ),
        (with(WEATHER, "kind = \"text\"", "kind = \"colour\""), "plugin.toml"),
    ];
    for (text, why) in cases {
        let e = parse_err(&text);
        assert!(e.contains(why), "expected {why:?}, got {e:?}");
    }
}

#[test]
fn a_plugin_needing_a_newer_api_or_victide_says_so() {
    let m = Manifest::parse(&with(WEATHER, "api = 1", "api = 2")).unwrap();
    assert_eq!(
        m.unmet(Version(0, 3, 0)).unwrap(),
        "needs plugin API 2; this VictiDE has 1"
    );
    let m = Manifest::parse(&with(WEATHER, ">=0.3.0", ">=0.4.0")).unwrap();
    assert_eq!(m.unmet(Version(0, 3, 0)).unwrap(), "needs VictiDE 0.4.0 or newer");
    assert!(Manifest::parse(WEATHER).unwrap().unmet(Version(0, 3, 0)).is_none());
}

#[test]
fn hosts_are_matched_exactly_or_by_subdomain() {
    assert!(valid_host("api.example.org") && valid_host("*.example.org") && valid_host("localhost"));
    let list = vec!["api.example.org".to_owned(), "*.cdn.example.net".to_owned()];
    assert!(host_allowed(&list, "api.example.org"));
    assert!(host_allowed(&list, "API.example.org"));
    assert!(!host_allowed(&list, "example.org"));
    assert!(!host_allowed(&list, "api.example.org.evil.com"));
    assert!(!host_allowed(&list, "evilapi.example.org"));
    assert!(host_allowed(&list, "a.cdn.example.net"));
    assert!(!host_allowed(&list, "cdn.example.net"));
    assert!(!host_allowed(&list, "a.cdn.example.net.evil"));
}

#[test]
fn literal_colours_fonts_and_radii_are_refused() {
    let refused = [
        ("kit.text({ text = \"x\", tone = \"#ff0000\" })", "colour"),
        ("local c = '#abc'", "colour"),
        ("local c = [[#11223344]]", "colour"),
        ("local c = \"rgb(1, 2, 3)\"", "colour"),
        ("local c = `hsl(10, 20%, 30%)`", "colour"),
        ("kit.card({ color = accent })", "\"color\""),
        ("kit.text({ text = 'x', font = 'Inter' })", "\"font\""),
        ("kit.text({ text = 'x', family = f })", "\"family\""),
        ("kit.card({\n  radius = 4,\n})", "line 2"),
        ("kit.card({ corner = 4 })", "\"corner\""),
        ("kit.text({ size_px = 30 })", "\"size_px\""),
        ("t.background = 1", "\"background\""),
        ("victi.indicator({ icon = \"sunny\" })", "the icon \"sunny\""),
    ];
    for (code, why) in refused {
        let e = check_luau(code).unwrap_err();
        assert!(e.contains(why), "{code}: {e}");
    }
    let fine = [
        "-- color = '#ff0000' in a comment is fine\nlocal x = 1",
        "--[[ font = 'Inter' ]] local y = 2",
        "local s = 'issue #12 is fixed'",
        "local font = 3 -- a variable of its own",
        "if t.color == nil then end",
        "local s = \"color = red\"",
        "victi.indicator({ icon = \"cloud-sun\", text = \"14°\" })",
        "kit.text({ text = 'x', tone = 'accent' })",
        "local colorful = 1; local fonts = 2",
    ];
    for code in fine {
        check_luau(code).unwrap_or_else(|e| panic!("{code}: {e}"));
    }
    assert!(is_colour(" #FFF ") && !is_colour("#12345") && !is_colour("#xyz"));
}

fn plugin_dir(root: &Path, manifest: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
    let id = Manifest::parse(manifest).unwrap().plugin.id;
    let d = root.join(&id);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("plugin.toml"), manifest).unwrap();
    for (name, text) in files {
        let p = d.join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    d
}

#[test]
fn the_folder_holds_only_what_a_plugin_may() {
    let t = tempfile::tempdir().unwrap();
    let d = plugin_dir(
        t.path(),
        WEATHER,
        &[("main.luau", "victi.log('hi')"), ("README.md", "x")],
    );
    let p = Plugin::load(&d, Origin::User).unwrap();
    let f = p.check().unwrap();
    assert!(f.asks.contains("network api.open-meteo.com"));
    for (name, body, why) in [
        ("bar.scn", "scene X {}", "a scene"),
        ("fx.wgsl", "fn shade() {}", "a shader"),
        ("f.ttf", "\0\x01\0\0", "a font"),
        ("tool.py", "print(1)", "not a kind of file"),
        ("pic.png", "not a png", "not a PNG"),
        ("x.luau", "local c = '#ff00ff'", "x.luau: writes the colour"),
    ] {
        std::fs::write(d.join(name), body).unwrap();
        let e = p.check().unwrap_err();
        assert!(e.contains(why), "{name}: {e}");
        std::fs::remove_file(d.join(name)).unwrap();
    }
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(d.join("README.md"), std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(p.check().unwrap_err().contains("executable"));
    std::fs::set_permissions(d.join("README.md"), std::fs::Permissions::from_mode(0o644)).unwrap();
    std::os::unix::fs::symlink("/etc/passwd", d.join("link")).unwrap();
    assert!(p.check().unwrap_err().contains("symbolic link"));
    std::fs::remove_file(d.join("link")).unwrap();
    std::fs::remove_file(d.join("main.luau")).unwrap();
    assert!(p.check().unwrap_err().contains("shell.main"));
}

#[test]
fn approvals_are_bound_to_the_files_and_survive_an_upgrade_of_victide() {
    let t = tempfile::tempdir().unwrap();
    let d = plugin_dir(t.path(), WEATHER, &[("main.luau", "victi.log('hi')")]);
    let p = Plugin::load(&d, Origin::User).unwrap();
    let mut a = Approvals::default();
    assert!(matches!(readiness(&p, &a), Readiness::NeedsApproval { .. }));
    let f = p.check().unwrap();
    a.record("weather", "1.0.0", &f.hash, f.asks.clone(), None);
    assert!(matches!(readiness(&p, &a), Readiness::Runs { .. }));
    // A later VictiDE reads the same files into other lines: still approved.
    let mut later = Approvals::default();
    later.record(
        "weather",
        "1.0.0",
        &f.hash,
        ["network api.open-meteo.com (read otherwise)".to_owned()].into(),
        None,
    );
    assert!(matches!(readiness(&p, &later), Readiness::Runs { .. }));
    // A changed file asks again, even asking no more.
    std::fs::write(d.join("main.luau"), "victi.log('changed')").unwrap();
    let r = readiness(&p, &a);
    assert!(
        matches!(&r, Readiness::NeedsApproval { new, .. } if new.is_empty()),
        "{r:?}"
    );
    assert!(r.why().contains("changed"));
    // Asking more marks what is new.
    let more = with(WEATHER, "[permissions]\n", "[permissions]\nnotify = true\n");
    std::fs::write(d.join("plugin.toml"), &more).unwrap();
    let p = Plugin::load(&d, Origin::User).unwrap();
    match readiness(&p, &a) {
        Readiness::NeedsApproval { new, .. } => assert_eq!(new, ["notify".to_owned()].into()),
        other => panic!("{other:?}"),
    }
}

#[test]
fn reserved_ids_are_the_systems_and_a_folder_is_named_after_its_id() {
    let t = tempfile::tempdir().unwrap();
    let m = with(WEATHER, "id = \"weather\"", "id = \"victi-weather\"");
    let d = plugin_dir(t.path(), &m, &[("main.luau", "")]);
    assert!(Plugin::load(&d, Origin::User).unwrap_err().contains("VictiDE's own id"));
    assert!(Plugin::load(&d, Origin::System).is_ok());
    let other = t.path().join("other");
    std::fs::rename(&d, &other).unwrap();
    assert!(
        Plugin::load(&other, Origin::System)
            .unwrap_err()
            .contains("not named after its id")
    );
}

#[test]
fn the_permissions_are_said_in_words_and_the_clipboard_loudly() {
    let m = Manifest::parse(&with(
        WEATHER,
        "[permissions]\n",
        "[permissions]\nclipboard_history = true\nread = [\"battery\"]\n",
    ))
    .unwrap();
    let words: Vec<String> = m.permissions.describe().into_iter().map(|(w, _)| w).collect();
    assert!(
        words.iter().any(|w| w.starts_with("CAN READ EVERYTHING YOU COPY")),
        "{words:?}"
    );
    assert!(words.iter().any(|w| w.contains("battery")));
    assert!(words.iter().any(|w| w.contains("api.open-meteo.com")));
}

/// What a consent shows is what is read: a name, an author, a description
/// or a reason that turns text round or hides characters in it is refused.
#[test]
fn a_consent_s_words_cannot_turn_round_or_hide() {
    for (from, to) in [
        ("name = \"Weather\"", "name = \"Weather \u{202E}gnippots\""),
        ("name = \"Weather\"", "name = \"We\u{200B}ather\""),
        ("name = \"Weather\"", "name = \"Weather\u{2067}\""),
        ("name = \"Weather\"", "name = \"Weather\"\nauthor = \"A\u{061C}B\""),
        ("network = \"the forecast\"", "network = \"the forecast \u{202D}only\""),
        (
            "name = \"Weather\"",
            "name = \"Weather\"\ndescription = \"soft\u{00AD}hyphen\"",
        ),
    ] {
        let e = parse_err(&with(WEATHER, from, to));
        assert!(e.contains("turns text round or hides"), "{to}: {e}");
    }
    // Right-to-left words themselves are words: kept.
    assert!(Manifest::parse(&with(WEATHER, "name = \"Weather\"", "name = \"מזג אוויר\"")).is_ok());
    assert!(Manifest::parse(&with(WEATHER, "name = \"Weather\"", "name = \"الطقس\"")).is_ok());
}

// ── keys and the screen (keys.rs; docs/plugins.md, "Keys", "The screen") ──

/// WEATHER with `extra` at the end and `perms` added to its [permissions].
fn keyed(perms: &str, extra: &str) -> String {
    format!(
        "{}\n{extra}\n",
        with(WEATHER, "[permissions]\n", &format!("[permissions]\n{perms}\n"))
    )
}

const SWITCHER_KEYS: &str = r#"
[[keys.actions]]
name = "switch"
label = "Switch windows"
chord = "Super+grave"

[[keys.actions]]
name = "resize"
label = "Resize mode"
chord = "Super+R"

[keys.mode]
action = "resize"
label = "Resize"
keys = { h = "narrower", l = "wider", Return = "done" }
"#;

#[test]
fn declared_shortcuts_and_a_mode_are_shown_in_the_consent_and_kept_in_the_approval() {
    let m = Manifest::parse(&keyed("keyboard_mode = true", SWITCHER_KEYS)).unwrap();
    let words: Vec<String> = m.permissions.describe().into_iter().map(|(w, _)| w).collect();
    assert!(
        words
            .iter()
            .any(|w| w == "adds keyboard shortcuts: Super+grave (Switch windows), Super+R (Resize mode)"),
        "{words:?}"
    );
    assert!(
        words
            .iter()
            .any(|w| w.starts_with("CAN TAKE THE KEYBOARD FOR A MOMENT") && w.contains("10 seconds")),
        "{words:?}"
    );
    let lines = m.permissions.lines();
    assert!(
        lines.contains("keyboard-mode") && lines.contains("key switch Super+grave"),
        "{lines:?}"
    );
    // A new shortcut is a new consent: the approval's lines change.
    let more = SWITCHER_KEYS.replace("chord = \"Super+grave\"", "chord = \"Super+Alt+grave\"");
    let m2 = Manifest::parse(&keyed("keyboard_mode = true", &more)).unwrap();
    assert_ne!(m.permissions.lines(), m2.permissions.lines());
}

#[test]
fn a_plugin_cannot_take_the_keys_the_session_needs() {
    for chord in [
        "Escape",
        "Super+Escape",
        "Ctrl+Alt+F2",
        "Ctrl+Alt+F12",
        "Ctrl+Alt+Delete",
        "Ctrl+Alt+BackSpace",
        "Alt+Print",
        "Super+L",
        "Ctrl+Alt+Shift+Escape",
        "A",
        "Shift+Q",
        "Space",
        "Return",
    ] {
        let k = format!("[[keys.actions]]\nname = \"x\"\nlabel = \"X\"\nchord = \"{chord}\"\n");
        let e = parse_err(&keyed("", &k));
        assert!(e.contains("keys.actions \"x\""), "{chord}: {e}");
    }
    // Function and media keys, and chords with a modifier, are fine.
    for chord in ["F9", "XF86AudioPlay", "Super+Shift+K", "Ctrl+Alt+F13"] {
        let k = format!("[[keys.actions]]\nname = \"x\"\nlabel = \"X\"\nchord = \"{chord}\"\n");
        assert!(Manifest::parse(&keyed("", &k)).is_ok(), "{chord}");
    }
}

#[test]
fn a_mode_needs_its_grant_its_own_action_and_a_bounded_table() {
    // No grant.
    assert!(parse_err(&keyed("", SWITCHER_KEYS)).contains("permissions.keyboard_mode"));
    // The grant without a mode.
    assert!(parse_err(&keyed("keyboard_mode = true", "")).contains("[keys.mode]"));
    // Started by an action it does not declare.
    let other = SWITCHER_KEYS.replace("action = \"resize\"", "action = \"nothing\"");
    assert!(parse_err(&keyed("keyboard_mode = true", &other)).contains("keys.mode.action"));
    // Escape listed; a chord with Ctrl; a timeout past the hard maximum.
    for (from, to, says) in [
        ("h = \"narrower\"", "Escape = \"stay\"", "Escape always ends the mode"),
        (
            "h = \"narrower\"",
            "\"Ctrl+h\" = \"narrower\"",
            "a key alone, or with Shift",
        ),
        (
            "label = \"Resize\"",
            "label = \"Resize\"\ntimeout = 61",
            "keys.mode.timeout",
        ),
        (
            "label = \"Resize\"",
            "label = \"Resize\"\ntimeout = 0",
            "keys.mode.timeout",
        ),
    ] {
        let k = SWITCHER_KEYS.replace(from, to);
        let e = parse_err(&keyed("keyboard_mode = true", &k));
        assert!(e.contains(says), "{to}: {e}");
    }
    // A table past its cap.
    let many: Vec<String> = (0..33).map(|i| format!("F{} = \"a{i}\"", i % 24 + 1)).collect();
    let big = format!(
        "[[keys.actions]]\nname = \"m\"\nlabel = \"M\"\n[keys.mode]\naction = \"m\"\n[keys.mode.keys]\n{}\n",
        many.join("\n")
    );
    // (F1..F24 repeat: TOML refuses a key twice before the cap is reached.)
    assert!(Manifest::parse(&keyed("keyboard_mode = true", &big)).is_err());
    let letters: Vec<String> = ('a'..='z')
        .chain('0'..='9')
        .map(|c| format!("\"{c}\" = \"k{c}\""))
        .collect();
    let big = format!(
        "[[keys.actions]]\nname = \"m\"\nlabel = \"M\"\n[keys.mode]\naction = \"m\"\n[keys.mode.keys]\n{}\n",
        letters.join("\n")
    );
    assert!(parse_err(&keyed("keyboard_mode = true", &big)).contains("1 to 32 keys"));
}

/// The panel's labels name the mode's own actions only, one line each;
/// Shift goes with a letter or a named key; a key is listed once.
#[test]
fn a_mode_s_labels_and_keys_are_its_own() {
    let k = format!("{SWITCHER_KEYS}[keys.mode.labels]\nnarrower = \"Narrower\"\nwider = \"Wider\"\n");
    let m = Manifest::parse(&keyed("keyboard_mode = true", &k)).unwrap();
    let mode = m.keys.mode.as_ref().unwrap();
    assert_eq!(mode.label_of("narrower"), "Narrower");
    assert_eq!(mode.label_of("done"), "done");
    for (extra, says) in [
        ("[keys.mode.labels]\nfly = \"Fly\"\n", "none of the mode's actions"),
        ("[keys.mode.labels]\nwider = \"A\\u202Eb\"\n", "one line"),
    ] {
        let e = parse_err(&keyed("keyboard_mode = true", &format!("{SWITCHER_KEYS}{extra}")));
        assert!(e.contains(says), "{extra}: {e}");
    }
    for (from, to, says) in [
        (
            "h = \"narrower\"",
            "\"Shift+1\" = \"narrower\"",
            "Shift goes with a letter",
        ),
        ("h = \"narrower\"", "h = \"narrower\", H = \"again\"", "listed twice"),
    ] {
        let e = parse_err(&keyed("keyboard_mode = true", &SWITCHER_KEYS.replace(from, to)));
        assert!(e.contains(says), "{to}: {e}");
    }
    let ok = SWITCHER_KEYS.replace(
        "h = \"narrower\"",
        "h = \"narrower\", \"Shift+h\" = \"much-narrower\", \"Shift+Left\" = \"far\"",
    );
    assert!(Manifest::parse(&keyed("keyboard_mode = true", &ok)).is_ok());
}

/// The prompts no plugin's mode, remap or screen grant may touch.
#[test]
fn password_and_polkit_prompts_are_protected() {
    use super::keys::protected_app;
    for a in [
        "gcr-prompter",
        "pinentry-qt",
        "pinentry-curses-whatever",
        "org.kde.polkit-kde-authentication-agent-1",
    ] {
        assert!(protected_app(a), "{a}");
    }
    for a in ["firefox", "org.gnome.Nautilus", ""] {
        assert!(!protected_app(a), "{a}");
    }
}

#[test]
fn remaps_need_their_grant_and_never_take_escape_vt_switching_or_the_panic_combination() {
    let one = "[[keys.remap]]\nfrom = \"Ctrl+H\"\nto = \"BackSpace\"\n";
    assert!(parse_err(&keyed("", one)).contains("permissions.remap_keys"));
    assert!(parse_err(&keyed("remap_keys = true", "")).contains("[[keys.remap]]"));
    let m = Manifest::parse(&keyed("remap_keys = true", one)).unwrap();
    let words: Vec<String> = m.permissions.describe().into_iter().map(|(w, _)| w).collect();
    assert!(
        words.iter().any(
            |w| w.starts_with("CHANGES WHAT KEYS DO: 1 of them, in every window") && w.contains(super::keys::PANIC)
        ),
        "{words:?}"
    );
    for (from, to) in [
        ("Escape", "Q"),
        ("Super+Escape", "Q"),
        ("Ctrl+Alt+F1", "Q"),
        ("Q", "Ctrl+Alt+F3"),
        ("Ctrl+Alt+Delete", "Q"),
        ("Q", "Ctrl+Alt+BackSpace"),
        ("Super+L", "Q"),
        ("Q", "Ctrl+Alt+Shift+Escape"),
        ("Q", "Q"),
    ] {
        let k = format!("[[keys.remap]]\nfrom = \"{from}\"\nto = \"{to}\"\n");
        assert!(
            Manifest::parse(&keyed("remap_keys = true", &k)).is_err(),
            "{from} -> {to}"
        );
    }
    // A key may become Escape.
    let k = "[[keys.remap]]\nfrom = \"Super+C\"\nto = \"Escape\"\n";
    assert!(Manifest::parse(&keyed("remap_keys = true", k)).is_ok());
    // Caps: remaps, layers; a remap twice in one layer.
    let many: String = (0..65)
        .map(|i| format!("[[keys.remap]]\napp = \"app{i}\"\nfrom = \"Ctrl+H\"\nto = \"BackSpace\"\n"))
        .collect();
    assert!(parse_err(&keyed("remap_keys = true", &many)).contains("at most 64 remaps"));
    let layers: String = (0..5)
        .map(|i| format!("[[keys.remap]]\nlayer = \"l{i}\"\nfrom = \"Ctrl+H\"\nto = \"BackSpace\"\n"))
        .collect();
    assert!(parse_err(&keyed("remap_keys = true", &layers)).contains("at most 4 layers"));
    let twice = format!("{one}{one}");
    assert!(parse_err(&keyed("remap_keys = true", &twice)).contains("remapped twice"));
    let app = "[[keys.remap]]\napp = \"bad app\"\nfrom = \"Ctrl+H\"\nto = \"BackSpace\"\n";
    assert!(parse_err(&keyed("remap_keys = true", app)).contains("not an app id"));
}

#[test]
fn the_screen_grants_are_loud_and_thumbnails_need_a_surface() {
    let m = Manifest::parse(&keyed("window_thumbnails = true\nscreen_colour = true", "")).unwrap();
    let words: Vec<String> = m.permissions.describe().into_iter().map(|(w, _)| w).collect();
    assert!(
        words
            .iter()
            .any(|w| w.starts_with("SHOWS LIVE PICTURES OF YOUR WINDOWS")),
        "{words:?}"
    );
    assert!(
        words.iter().any(|w| w.starts_with("READS YOUR SCREEN'S COLOURS")),
        "{words:?}"
    );
    let lines = m.permissions.lines();
    assert!(lines.contains("window-thumbnails") && lines.contains("screen-colour"));
    // An indicator alone has nowhere to show a thumbnail.
    let bare = with(
        WEATHER,
        "provides = [\"indicator\", \"applet\"]",
        "provides = [\"indicator\"]",
    );
    let e = parse_err(&with(
        &bare,
        "[permissions]\n",
        "[permissions]\nwindow_thumbnails = true\n",
    ));
    assert!(e.contains("window_thumbnails"), "{e}");
}

#[test]
fn a_plugin_s_shortcut_never_takes_a_bound_key_and_the_person_s_choice_wins() {
    use super::keys::{Overrides, effective};
    let m = Manifest::parse(&keyed("keyboard_mode = true", SWITCHER_KEYS)).unwrap();
    let other = Manifest::parse(&keyed(
        "",
        "[[keys.actions]]\nname = \"grab\"\nlabel = \"Grab\"\nchord = \"Super+grave\"\n",
    ))
    .unwrap();
    let taken = vec![("Super+R".parse().unwrap(), "bound to Resize (metator.toml)".to_owned())];
    let none = Overrides::new();
    let b = effective([("a", &m.keys), ("b", &other.keys)], &none, &taken);
    // The window manager's Super+R wins; the first plugin's Super+grave wins over the second's.
    assert_eq!(b[0].chord.as_deref(), Some("Super+grave"));
    assert_eq!(b[1].chord, None);
    assert!(
        b[1].note.contains("Super+R is already bound to Resize"),
        "{}",
        b[1].note
    );
    assert_eq!(b[2].chord, None);
    assert!(b[2].note.contains("a's \"Switch windows\""), "{}", b[2].note);
    // The person rebinds one and removes another; a reserved choice is refused.
    let mut o = Overrides::new();
    o.entry("a".into())
        .or_default()
        .insert("resize".into(), "Super+Alt+R".into());
    o.entry("a".into()).or_default().insert("switch".into(), String::new());
    o.entry("b".into())
        .or_default()
        .insert("grab".into(), "Ctrl+Alt+F2".into());
    let b = effective([("a", &m.keys), ("b", &other.keys)], &o, &taken);
    assert_eq!(b[0].chord, None);
    assert_eq!(b[0].note, "removed in Settings");
    assert_eq!(b[1].chord.as_deref(), Some("Super+Alt+R"));
    assert_eq!(b[2].chord, None);
    assert!(b[2].note.contains("kept by the session"), "{}", b[2].note);
}

/// A hostile manifest: every way of asking for more than the grants allow
/// at once is refused, never partly kept.
#[test]
fn a_hostile_manifest_s_keys_are_refused_whole() {
    for k in [
        // A mode without its action, a remap without its grant.
        "[keys.mode]\naction = \"x\"\nkeys = { a = \"b\" }\n",
        // Hidden characters in a label shown at consent.
        "[[keys.actions]]\nname = \"x\"\nlabel = \"Safe\u{202E}evil\"\nchord = \"Super+K\"\n",
        // An action name that is not one.
        "[[keys.actions]]\nname = \"../x\"\nlabel = \"X\"\n",
        // An unknown field.
        "[[keys.actions]]\nname = \"x\"\nlabel = \"X\"\nglobal = true\n",
        // Seventeen shortcuts.
        &(0..17)
            .map(|i| format!("[[keys.actions]]\nname = \"a{i}\"\nlabel = \"A\"\n"))
            .collect::<String>(),
    ] {
        assert!(Manifest::parse(&keyed("", k)).is_err(), "{k}");
        assert!(
            Manifest::parse(&keyed("keyboard_mode = true\nremap_keys = true", k)).is_err(),
            "{k}"
        );
    }
}
