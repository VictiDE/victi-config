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

#[test]
fn arranging_the_shell_is_asked_for_loudly_and_approved_as_a_line() {
    let text = with(WEATHER, "[permissions]\n", "[permissions]\narrange = true\n");
    let m = Manifest::parse(&with(
        &text,
        "[permissions.why]\n",
        "[permissions.why]\narrange = \"keeps the panel tidy\"\n",
    ))
    .unwrap();
    assert!(m.permissions.lines().contains("arrange"));
    let said = m.permissions.describe();
    let (words, why) = said
        .iter()
        .find(|(w, _)| w.starts_with("CAN HIDE, MOVE AND ADD"))
        .expect("said");
    assert!(words.contains("PANEL AND MENUS"), "{words}");
    assert!(words.contains("never the recording"), "{words}");
    assert_eq!(why, "keeps the panel tidy");
    assert!(
        !Manifest::parse(WEATHER)
            .unwrap()
            .permissions
            .lines()
            .contains("arrange")
    );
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
