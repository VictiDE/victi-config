//! Manifests, the kinds' rules, the scan, finding looks.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use super::scan::check_dir;
use super::*;

const STYLE: &str = r##"
[look]
id = "victi-classic"
name = "Victi Classic"
version = "1.0.0"
author = "VictiDE"
licence = "GPL-3.0-only"
kind = "style"
previews = ["previews/dark.png"]

[requires]
victide = ">=0.3.0"
language = "0.9"

[style.tokens]
radius_island = 4
bar_strip = 1

[style.glass]
tint_island_on = "48%"

[style.colors]
fg = { dark = "#f4f6f8", light = "#101317" }

[style.palette]
border_active = "#7aa2f7"
surface = { dark = "#101418", light = "#eef1f5" }

[style.motion]
spring_stiffness = 900.0
open = "shaders/open.wgsl"

[[suggest]]
file = "shell.toml"
key = "bar.position"
value = "bottom"
why = "the strip sits at the bottom"
"##;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";

fn write(dir: &Path, rel: &str, bytes: &[u8]) {
    let p = dir.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

fn style_dir(root: &Path) -> std::path::PathBuf {
    let d = root.join("victi-classic");
    write(&d, "look.toml", STYLE.as_bytes());
    write(&d, "previews/dark.png", PNG);
    write(
        &d,
        "shaders/open.wgsl",
        b"fn open_color(c: vec2<f32>, a: WindowAnim) -> vec4<f32> { return window_picture(c); }\n",
    );
    write(&d, "README.md", b"Victi Classic\n");
    d
}

fn parts_manifest(extra: &str) -> String {
    format!(
        r#"
[look]
id = "aurora"
name = "Aurora"
version = "1.0.0"
kind = "parts"

[parts.bar]
scene = "bar/bar.scn"
services = ["clock", "audio"]
run = ["date"]
{extra}
"#
    )
}

fn parts_dir(root: &Path, extra: &str, scene: &str, luau: &str) -> std::path::PathBuf {
    let d = root.join("aurora");
    write(&d, "look.toml", parts_manifest(extra).as_bytes());
    write(&d, "bar/bar.scn", scene.as_bytes());
    write(&d, "bar/bar.luau", luau.as_bytes());
    d
}

#[test]
fn a_style_manifest_reads() {
    let m = Manifest::parse(STYLE).unwrap();
    assert_eq!(m.look.kind, Kind::Style);
    assert_eq!(m.version(), Version(1, 0, 0));
    assert!(m.unmet(Version(0, 3, 0), Some(Level(0, 9))).is_none());
    assert_eq!(
        m.unmet(Version(0, 2, 4), None).as_deref(),
        Some("needs VictiDE 0.3.0 or newer")
    );
    // A look made for an older VictiDE says what helps: its newer package.
    let mut old = m.clone();
    old.requires.victide = Some(">=0.2, <0.3".into());
    assert_eq!(
        old.unmet(Version(0, 3, 0), None).as_deref(),
        Some("was made for VictiDE >=0.2, <0.3 and needs a newer package of it to run with VictiDE 0.3.0")
    );
    assert!(
        m.unmet(Version(0, 3, 0), Some(Level(0, 8)))
            .unwrap()
            .contains("scene language 0.9")
    );
    let o = style::overrides(&m.style).unwrap();
    assert_eq!(o["lib/theme.scn"]["fg_dark"], style::Literal::Color("#f4f6f8".into()));
    assert_eq!(o["lib/theme.scn"]["fg_light"], style::Literal::Color("#101317".into()));
    assert_eq!(o["lib/glass.scn"]["tint_island_on"], style::Literal::Percent(48.0));
}

#[test]
fn manifests_are_refused_for_what_they_get_wrong() {
    let bad = |from: &str, to: &str| Manifest::parse(&STYLE.replace(from, to)).unwrap_err();
    assert!(bad("id = \"victi-classic\"", "id = \"Victi Classic\"").contains("look.id"));
    assert!(bad("id = \"victi-classic\"", "id = \"../etc\"").contains("look.id"));
    assert!(bad("version = \"1.0.0\"", "version = \"one\"").contains("look.version"));
    assert!(bad("kind = \"style\"", "kind = \"theme\"").contains("look.toml"));
    assert!(bad("radius_island = 4", "radius_island = true").contains("style.tokens.radius_island"));
    assert!(bad("radius_island = 4", "\"radius island\" = 4").contains("not a name"));
    assert!(bad("tint_island_on = \"48%\"", "tint_island_on = \"if(a, 1, 2)\"").contains("tint_island_on"));
    assert!(bad("fg = {", "gradient = {").contains("not a colour role"));
    assert!(bad("border_active = \"#7aa2f7\"", "border_active = \"blue\"").contains("style.palette"));
    assert!(bad("spring_stiffness = 900.0", "spring_stiffness = 1.0").contains("spring_stiffness"));
    assert!(bad("open = \"shaders/open.wgsl\"", "open = \"/etc/shadow\"").contains("inside the look"));
    assert!(bad("open = \"shaders/open.wgsl\"", "open = \"../x.wgsl\"").contains("inside the look"));
    assert!(bad("value = \"bottom\"", "value = \"sideways\"").contains("suggest"));
    assert!(bad("file = \"shell.toml\"", "file = \"/etc/passwd\"").contains("suggest"));
    assert!(bad("[requires]", "[requires]\nno_such = 1").contains("look.toml"));
    assert!(bad("[style.tokens]", "post_install = \"rm -rf ~\"\n[style.tokens]").contains("look.toml"));
    assert!(bad("victide = \">=0.3.0\"", "victide = \"newest\"").contains("victide"));
}

#[test]
fn a_style_may_choose_the_workspace_transition() {
    let with = |kind: &str| {
        Manifest::parse(&STYLE.replace(
            "spring_stiffness = 900.0",
            &format!("spring_stiffness = 900.0\nworkspace = \"{kind}\""),
        ))
    };
    assert_eq!(
        with("fade").unwrap().style.motion.workspace,
        Some(crate::WorkspaceMotion::Fade)
    );
    assert_eq!(
        with("none").unwrap().style.motion.workspace,
        Some(crate::WorkspaceMotion::None)
    );
    assert!(with("zoom").unwrap_err().contains("look.toml"));
    assert_eq!(
        Manifest::parse(STYLE).unwrap().style.motion.workspace,
        None,
        "unset: the person's"
    );
}

#[test]
fn the_lock_and_the_dialogs_are_never_replaced() {
    for name in ["lock", "greeter", "polkit", "netagent", "portal", "welcome"] {
        let text = parts_manifest("").replace("[parts.bar]", &format!("[parts.{name}]"));
        let e = Manifest::parse(&text).unwrap_err();
        assert!(e.contains("no look may replace"), "{name}: {e}");
    }
    let e = Manifest::parse(&parts_manifest("").replace("[parts.bar]", "[parts.taskbar]")).unwrap_err();
    assert!(e.contains("not a part of the shell"), "{e}");
    for s in [
        "polkit",
        "polkit.*",
        "netagent.*",
        "auth",
        "pairing",
        "say:victi-lock",
        "say:*",
    ] {
        let text = parts_manifest("").replace("\"clock\", \"audio\"", &format!("\"clock\", \"{s}\""));
        assert!(Manifest::parse(&text).unwrap_err().contains("never granted"), "{s}");
    }
    let shell = "[look]\nid = \"vitreus\"\nname = \"V\"\nversion = \"1.0.0\"\nkind = \"shell\"\n[shell]\nentry = \"v.plm\"\nkeep = [\"lock\"]\n";
    assert!(Manifest::parse(shell).unwrap_err().contains("shell.keep"));
}

#[test]
fn kinds_hold_what_they_may() {
    let style_with_parts = format!("{STYLE}\n[parts.bar]\nscene = \"bar/bar.scn\"\n");
    assert!(
        Manifest::parse(&style_with_parts)
            .unwrap_err()
            .contains("style look has no [parts]")
    );
    let empty_parts = "[look]\nid = \"a\"\nname = \"A\"\nversion = \"1.0.0\"\nkind = \"parts\"\n";
    assert!(Manifest::parse(empty_parts).unwrap_err().contains("at least one part"));
    let shell = "[look]\nid = \"vitreus\"\nname = \"Vitreus\"\nversion = \"1.0.0\"\nkind = \"shell\"\n[shell]\nentry = \"vitreus.plm\"\nsatellites = [\"lockscreen/lockscreen.plm\"]\nautostart = [[\"bin/vitreus-keep\", \"x.plm\"]]\nkeep = [\"notifications\"]\n[shell.suggest]\nfixed_workspaces = 10\n";
    let m = Manifest::parse(shell).unwrap();
    assert!(m.shell.as_ref().unwrap().keep.contains(&"notifications".to_owned()));
    assert!(
        Manifest::parse(&shell.replace("bin/vitreus-keep", "/usr/bin/rm"))
            .unwrap_err()
            .contains("autostart")
    );
}

#[test]
fn a_style_folder_holds_no_logic() {
    let root = tempfile::tempdir().unwrap();
    let d = style_dir(root.path());
    let m = Manifest::parse(STYLE).unwrap();
    let f = check_dir(&d, &m).unwrap();
    assert!(f.asks.is_empty());
    assert_eq!(f.hash.len(), 64);

    write(&d, "logic.luau", b"run(\"curl\", {\"x\"})\n");
    assert!(check_dir(&d, &m).unwrap_err().contains("logic in a style"));
    std::fs::remove_file(d.join("logic.luau")).unwrap();

    write(&d, "bar.scn", b"scene X {}\n");
    assert!(check_dir(&d, &m).unwrap_err().contains("a scene in a style"));
    std::fs::remove_file(d.join("bar.scn")).unwrap();

    write(&d, "tool", b"#!/bin/sh\n");
    std::fs::set_permissions(d.join("tool"), std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(check_dir(&d, &m).unwrap_err().contains("executable"));
    std::fs::remove_file(d.join("tool")).unwrap();

    write(&d, "previews/dark.png", b"not a picture");
    assert!(check_dir(&d, &m).unwrap_err().contains("not a PNG"));
    write(&d, "previews/dark.png", PNG);

    std::os::unix::fs::symlink("/etc/passwd", d.join("README")).unwrap();
    assert!(check_dir(&d, &m).unwrap_err().contains("symbolic link"));
    std::fs::remove_file(d.join("README")).unwrap();

    std::fs::remove_file(d.join("shaders/open.wgsl")).unwrap();
    assert!(check_dir(&d, &m).unwrap_err().contains("is not in the look"));
}

#[test]
fn the_hash_follows_content_and_the_executable_bit() {
    let root = tempfile::tempdir().unwrap();
    let d = style_dir(root.path());
    let m = Manifest::parse(STYLE).unwrap();
    let a = check_dir(&d, &m).unwrap().hash;
    write(&d, "README.md", b"Victi Classic!\n");
    let b = check_dir(&d, &m).unwrap().hash;
    assert_ne!(a, b);
    write(&d, "files.sha256", b"anything\n");
    assert_eq!(
        check_dir(&d, &m).unwrap().hash,
        b,
        "the package's own files are not content"
    );
}

#[test]
fn what_a_parts_look_asks_is_found_and_must_be_declared() {
    let root = tempfile::tempdir().unwrap();
    let scene = "scene Bar {\n permissions { services: \"clock\", \"audio\"; run: \"date\" }\n}\n";
    let d = parts_dir(root.path(), "", scene, "run(\"date\", {\"+%H\"}, f)\nspawn(\"date\")\n");
    let m = Manifest::parse(&parts_manifest("")).unwrap();
    let f = check_dir(&d, &m).unwrap();
    assert!(f.asks.programs.contains("date"));
    assert!(!f.asks.network());
    assert!(f.asks.lines().contains("service bar audio"));

    // A scene asking more than its part declares.
    let d = parts_dir(
        root.path(),
        "",
        &scene.replace("\"audio\"", "\"audio\", \"tray.*\""),
        "",
    );
    assert!(check_dir(&d, &m).unwrap_err().contains("does not declare"));

    // The network, found and not declared; then declared.
    let d = parts_dir(root.path(), "", scene, "run(\"curl\", {\"https://x\"}, f)\n");
    let e = check_dir(&d, &m).unwrap_err();
    assert!(e.contains("does not use the network, but runs curl"), "{e}");
    let m2 = Manifest::parse(&parts_manifest("network = true\nwhy = \"weather\"")).unwrap();
    let f = check_dir(&d, &m2).unwrap();
    assert!(f.asks.network_programs.contains("curl"));
    assert!(
        f.asks
            .describe()
            .iter()
            .any(|l| l.contains("curl (reaches the network)"))
    );

    // Never granted, even if declared somewhere else.
    let d = parts_dir(root.path(), "", &scene.replace("\"audio\"", "\"polkit.*\""), "");
    assert!(check_dir(&d, &m).unwrap_err().contains("never granted"));

    // An interpreter.
    let d = parts_dir(root.path(), "", scene, "run(\"sh\", {\"-c\", x})\n");
    let f = check_dir(&d, &m).unwrap();
    assert!(f.asks.interpreters.contains("sh"));
}

#[test]
fn a_shells_programs_are_listed_loudly() {
    let root = tempfile::tempdir().unwrap();
    let d = root.path().join("vitreus");
    let text = "[look]\nid = \"vitreus\"\nname = \"Vitreus\"\nversion = \"1.0.0\"\nkind = \"shell\"\n[shell]\nentry = \"vitreus.plm\"\nnetwork = true\nservices = [\"clock\"]\n";
    write(&d, "look.toml", text.as_bytes());
    write(&d, "vitreus.plm", b"scene V { permissions { services: \"clock\" } }\n");
    write(&d, "bin/vitreus-weather", b"#!/bin/sh\ncurl -s https://wttr.in\n");
    std::fs::set_permissions(d.join("bin/vitreus-weather"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let m = Manifest::parse(text).unwrap();
    let f = check_dir(&d, &m).unwrap();
    assert!(f.asks.bin.contains("bin/vitreus-weather"));
    assert!(f.asks.network_programs.contains("curl"));
    assert!(
        f.asks
            .describe()
            .iter()
            .any(|l| l.contains("runs its own programs with your rights"))
    );
    // Executables outside bin/ are refused even in a shell.
    write(&d, "tool", b"#!/bin/sh\n");
    std::fs::set_permissions(d.join("tool"), std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(check_dir(&d, &m).unwrap_err().contains("executable"));
}

#[test]
fn a_shell_answers_victides_orders_only_for_the_parts_it_replaces() {
    let base = "[look]\nid = \"vitreus\"\nname = \"Vitreus\"\nversion = \"1.0.0\"\nkind = \"shell\"\n[shell]\nentry = \"vitreus.plm\"\nkeep = [\"notifications\"]\n";
    let m = Manifest::parse(&format!(
        "{base}[shell.msg]\n\"launcher toggle\" = [\"pleamar\", \"--say\", \"vitreus\", \"emit launch_toggle\"]\n\"osd volume up\" = [\"bin/vol\", \"up\"]\n"
    ))
    .unwrap();
    let sh = m.shell.as_ref().unwrap();
    assert_eq!(sh.msg["launcher toggle"][0], "pleamar");
    assert_eq!(sh.msg["osd volume up"], ["bin/vol", "up"]);
    assert!(sh.wallpaper.is_empty());
    // Not a part, a kept part, an empty command, a path out of bin/.
    for (order, cmd, says) in [
        ("look apply x", "[\"true\"]", "replaceable part"),
        ("notifications centre", "[\"true\"]", "kept"),
        ("launcher toggle", "[]", "empty command"),
        ("launcher toggle", "[\"/usr/bin/x\"]", "bin/"),
    ] {
        let e = Manifest::parse(&format!("{base}[shell.msg]\n\"{order}\" = {cmd}\n")).unwrap_err();
        assert!(e.contains(says), "{order}: {e}");
    }
    // The wallpaper's command: a program or a file of bin/, not with the
    // wallpaper kept.
    let w = Manifest::parse(&format!("{base}wallpaper = [\"awww\", \"img\"]\n")).unwrap();
    assert_eq!(w.shell.as_ref().unwrap().wallpaper, ["awww", "img"]);
    assert!(Manifest::parse(&format!("{base}wallpaper = [\"/usr/bin/awww\"]\n")).is_err());
    let kept = base.replace("[\"notifications\"]", "[\"wallpaper\"]");
    assert!(Manifest::parse(&format!("{kept}wallpaper = [\"awww\", \"img\"]\n")).is_err());
    // Its programs are among those it runs, as listed before it is installed.
    let root = tempfile::tempdir().unwrap();
    let d = root.path().join("vitreus");
    let text = format!("{base}[shell.msg]\n\"session\" = [\"wpctl\", \"x\"]\n");
    write(&d, "look.toml", text.as_bytes());
    write(&d, "vitreus.plm", b"scene V { }\n");
    let f = check_dir(&d, &Manifest::parse(&text).unwrap()).unwrap();
    assert!(f.asks.programs.contains("wpctl"), "{:?}", f.asks.programs);
}

#[test]
fn faces_are_layout_and_style_only() {
    assert!(scan::check_face("scene Lock { text clock { at: 1, 2 } }\n", "f.scn").is_ok());
    assert!(scan::check_face("scene Lock { permissions { services: \"auth\" } }", "f.scn").is_err());
    assert!(scan::check_face("scene Lock { service clock as c { time: text } }", "f.scn").is_err());
    assert!(scan::check_face("import \"/etc/x.scn\"\nscene Lock {}", "f.scn").is_err());
    assert!(scan::check_face("import \"../../x.scn\"\nscene Lock {}", "f.scn").is_err());
    assert!(scan::check_face("import \"../lib/tokens.scn\"\nscene Lock {}", "f.scn").is_ok());
}

#[test]
fn a_face_is_declared_with_its_anchor_size_and_motion() {
    let base = "[look]\nid = \"night\"\nname = \"Night\"\nversion = \"1.0.0\"\nkind = \"style\"\n";
    let m = Manifest::parse(&format!(
        "{base}[lock]\nface = \"face/lock.scn\"\nanchor = \"bottom-left\"\nsize = \"large\"\nmotion = \"continuous\"\n[greeter]\nface = \"face/greeter.scn\"\nanchor = \"right-third\"\n"
    ))
    .unwrap();
    let (scene, how) = m.face_of(manifest::FaceOf::Lock).unwrap();
    assert_eq!(scene, "face/lock.scn");
    assert_eq!(
        (how.anchor, how.size, how.motion),
        (
            manifest::Anchor::BottomLeft,
            manifest::ZoneSize::Large,
            manifest::FaceMotion::Continuous
        )
    );
    let (_, how) = m.face_of(manifest::FaceOf::Greeter).unwrap();
    assert_eq!(
        (how.anchor, how.motion),
        (manifest::Anchor::RightThird, manifest::FaceMotion::Still)
    );
    // The defaults: the middle, medium, still.
    let m = Manifest::parse(&format!("{base}[lock]\nface = \"face/lock.scn\"\n")).unwrap();
    let (_, how) = m.face_of(manifest::FaceOf::Lock).unwrap();
    assert_eq!(
        (how.anchor, how.size),
        (manifest::Anchor::Center, manifest::ZoneSize::Medium)
    );
    assert!(m.face_of(manifest::FaceOf::Greeter).is_none());
    for (extra, part) in [
        ("[face]\nlock = \"face/lock.scn\"\n", "[lock] face"),
        ("[lock]\nanchor = \"left-third\"\n", "without a face"),
        (
            "[lock]\nface = \"face/lock.scn\"\nanchor = \"top-right\"\n",
            "top-right",
        ),
        ("[lock]\nface = \"face/lock.scn\"\nsize = \"huge\"\n", "huge"),
        ("[lock]\nface = \"../lock.scn\"\n", "inside the look"),
        ("[lock]\nface = \"face/lock.png\"\n", "not a scene"),
        ("[greeter]\nface = \"face/g.scn\"\nsize = \"small\"\n", "its own size"),
        ("[lock]\nface = \"face/lock.scn\"\nwhere = 1\n", "where"),
    ] {
        let e = Manifest::parse(&format!("{base}{extra}")).unwrap_err();
        assert!(e.contains(part), "{extra}: {e}");
    }
}

#[test]
fn looks_are_found_by_id_the_users_first_but_never_for_victis_own() {
    let root = tempfile::tempdir().unwrap();
    let user = root.path().join("data/victi/looks");
    let system = root.path().join("sys");
    // A user's "victi-classic" must not pass for VictiDE's.
    style_dir(&user);
    style_dir(&system);
    let aurora_text = STYLE.replace("victi-classic", "aurora");
    write(&user.join("aurora"), "look.toml", aurora_text.as_bytes());
    let _env = EnvGuard::set(&[
        ("XDG_DATA_HOME", root.path().join("data").to_str().unwrap()),
        ("VICTI_LOOKS_SYSTEM", system.to_str().unwrap()),
    ]);
    let classic = find("victi-classic").unwrap();
    assert_eq!(classic.origin, Origin::System);
    let a = find("aurora").unwrap();
    assert_eq!(a.origin, Origin::User);
    assert_eq!(find("victi").unwrap().origin, Origin::BuiltIn);
    assert!(find("nope").is_err());
    assert!(find("../x").is_err());
    let (looks, bad) = list();
    let ids: Vec<&str> = looks.iter().map(Look::id).collect();
    assert_eq!(ids[0], "victi");
    assert!(ids.contains(&"aurora") && ids.contains(&"victi-classic"));
    assert!(
        bad.iter()
            .any(|(p, e)| p.starts_with(&user) && e.contains("VictiDE's own id"))
    );
}

#[test]
fn the_frame_palette_lies_under_the_persons_own() {
    let m = Manifest::parse(STYLE).unwrap();
    let mut shared = crate::SharedConfig::default();
    let push = palette_to_push(&m, &shared);
    assert!(push.contains(&("border_active", "#7aa2f7".parse().unwrap())));
    assert!(push.contains(&("surface", "#101418".parse().unwrap())));
    shared.theme.palette.border_active = Some("#ff0000".parse().unwrap());
    shared.appearance.scheme = crate::Scheme::Light;
    let push = palette_to_push(&m, &shared);
    assert!(
        !push.iter().any(|(n, _)| *n == "border_active"),
        "the person's colour wins"
    );
    assert!(push.contains(&("surface", "#eef1f5".parse().unwrap())));
    assert_eq!(
        effective_palette(&m, &shared).border_active,
        Some("#ff0000".parse().unwrap())
    );
}

#[test]
fn victi_toml_names_the_look() {
    let c =
        crate::load_str::<crate::SharedConfig>(Path::new("victi.toml"), "[look]\nid = \"victi-classic\"\n").unwrap();
    assert_eq!(c.look.id, "victi-classic");
    assert_eq!(crate::SharedConfig::default().look.id, "victi");
    assert!(crate::load_str::<crate::SharedConfig>(Path::new("victi.toml"), "[look]\nid = \"A B\"\n").is_err());
    assert!(crate::load_str::<crate::SharedConfig>(Path::new("victi.toml"), "[look]\nname = \"x\"\n").is_err());
}

/// Sets environment variables for one test at a time (they are the
/// process's), and puts them back.
pub(crate) struct EnvGuard {
    old: Vec<(String, Option<std::ffi::OsString>)>,
    _lock: std::sync::MutexGuard<'static, ()>,
}

static ENV: std::sync::Mutex<()> = std::sync::Mutex::new(());

impl EnvGuard {
    pub(crate) fn set(vars: &[(&str, &str)]) -> EnvGuard {
        let lock = ENV.lock().unwrap_or_else(|e| e.into_inner());
        let mut old = Vec::new();
        for (k, v) in vars {
            old.push(((*k).to_owned(), std::env::var_os(k)));
            // SAFETY: tests that change the environment hold ENV.
            unsafe { std::env::set_var(k, v) };
        }
        EnvGuard { old, _lock: lock }
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        for (k, v) in self.old.drain(..) {
            // SAFETY: as in `set`.
            unsafe {
                match v {
                    Some(v) => std::env::set_var(&k, v),
                    None => std::env::remove_var(&k),
                }
            }
        }
    }
}

#[test]
fn a_shell_looks_missing_programs_are_listed_with_what_stops_working() {
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let own = bin.join("look-own");
    std::fs::write(&own, "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(&own, std::fs::Permissions::from_mode(0o755)).unwrap();
    let text = "[look]\nid = \"vitreus\"\nname = \"V\"\nversion = \"1.0.0\"\nkind = \"shell\"\n[shell]\nentry = \"v.plm\"\n\
                autostart = [[\"no-such-daemon-x5\"], [\"sh\", \"-c\", \"true\"], [\"bin/look-own\"]]\n\
                [shell.optional]\nno-such-daemon-x5 = \"the wallpaper\"\nno-such-grabber-x5 = \"screenshots\"\nlook-own = \"its own\"\nsh = \"never missing\"\n";
    let m = Manifest::parse(text).unwrap();
    let missing = missing_programs(&m, Some(dir.path()), None);
    assert_eq!(
        missing,
        [
            ("no-such-daemon-x5".to_owned(), "the wallpaper".to_owned()),
            ("no-such-grabber-x5".to_owned(), "screenshots".to_owned()),
        ]
    );
    // An autostart program without a line of its own says what is not started.
    let m = Manifest::parse(&text.replace("no-such-daemon-x5 = \"the wallpaper\"\n", "")).unwrap();
    let missing = missing_programs(&m, Some(dir.path()), None);
    assert!(
        missing[0]
            .1
            .contains("`no-such-daemon-x5`, which the look starts with itself"),
        "{missing:?}"
    );
    assert!(program_found(
        "sh",
        &[std::path::PathBuf::from("/bin"), std::path::PathBuf::from("/usr/bin")]
    ));
    assert!(program_found(own.to_str().unwrap(), &[]));
}

/// `[shell] settings`: whether the look shows (and changes) VictiDE's
/// settings; unsaid, it does not.
#[test]
fn a_shell_look_says_whether_it_changes_victide_s_settings() {
    let base = "[look]\nid = \"v\"\nname = \"V\"\nversion = \"1.0.0\"\nkind = \"shell\"\n[shell]\nentry = \"v.plm\"\n";
    assert!(!Manifest::parse(base).unwrap().shell.unwrap().settings);
    let says = format!("{base}settings = true\n");
    assert!(Manifest::parse(&says).unwrap().shell.unwrap().settings);
    let wrong = format!("{base}settings = \"yes\"\n");
    assert!(Manifest::parse(&wrong).is_err());
}

/// `[shell.owns]`: VictiDE's settings the shell has a control of its own
/// for, by id (a setting, or a part only VictiDE's Settings draws), each
/// with its page's name; an id VictiDE does not have is refused.
#[test]
fn a_shell_look_names_the_settings_it_has_its_own_control_for() {
    let base = "[look]\nid = \"v\"\nname = \"V\"\nversion = \"1.0.0\"\nkind = \"shell\"\n[shell]\nentry = \"v.plm\"\n";
    assert!(Manifest::parse(base).unwrap().shell.unwrap().owns.is_empty());
    let owns = format!("{base}[shell.owns]\naccent = \"Theme\"\n\"open:appearance:pictures\" = \"Wallpaper\"\n");
    let m = Manifest::parse(&owns).unwrap().shell.unwrap();
    assert_eq!(m.owns.get("accent").map(String::as_str), Some("Theme"));
    assert_eq!(m.owns.len(), 2);
    for wrong in [
        "nothing = \"Theme\"",
        "\"open:appearance:nowhere\" = \"Wallpaper\"",
        "accent = \"\"",
    ] {
        let text = format!("{base}[shell.owns]\n{wrong}\n");
        assert!(Manifest::parse(&text).is_err(), "{wrong}");
    }
}

/// A command line given as one text: its program, not a piece of shell. A
/// line that needs a shell runs `sh`, and says so.
#[test]
fn a_command_line_is_read_as_a_shell_reads_it() {
    use super::scan::{line_programs, luau_targets};
    let t = |s: &str| luau_targets(s).into_iter().collect::<Vec<_>>();
    assert_eq!(t("spawn('pleamar --say v \"emit x\"')"), ["pleamar"]);
    assert_eq!(
        t("spawn('PATH=\"$HOME/.local/bin:$PATH\" vitreus-files')"),
        ["sh", "vitreus-files"]
    );
    assert_eq!(t("spawn('t=$(command -v foot kitty | head -n1); exec \"$t\"')"), ["sh"]);
    assert_eq!(t("spawn(\"xdg-open '\" .. url .. \"'\")"), ["xdg-open"]);
    assert_eq!(t("run(\"date\", {\"+%H\"}, f)"), ["date"]);
    assert_eq!(t("spawn('/usr/bin/foot -e htop')"), ["foot"]);
    assert_eq!(t("run(\"say \\\"hi\\\" now\")"), ["say"]);
    assert_eq!(t("run(x, {})"), ["?"]);
    assert_eq!(line_programs("LANG=C sort -u"), ["sort", "sh"]);
    assert_eq!(line_programs("a; b"), ["sh"]);
    for bogus in ["bin:$PATH\"", "t=$(command"] {
        let all: Vec<String> = [
            "spawn('PATH=\"$HOME/.local/bin:$PATH\" vitreus-files')",
            "spawn('t=$(command -v xdg-terminal-exec kitty foot |head -n1)')",
        ]
        .iter()
        .flat_map(|s| luau_targets(s))
        .collect();
        assert!(!all.iter().any(|p| p == bogus), "{all:?}");
    }
}

/// What a look changes, each with its verb: `victi-look info` lists them
/// one a line, the install dialog says "It …; …".
#[test]
fn a_look_s_changes_each_have_one_verb() {
    let base = "[look]\nid = \"v\"\nname = \"V\"\nversion = \"1.0.0\"\nkind = \"shell\"\n[shell]\nentry = \"v.plm\"\nsettings = true\n";
    let m = Manifest::parse(base).unwrap();
    let c = changes(&m);
    assert!(c.contains(&"replaces the whole shell".to_owned()), "{c:?}");
    for line in &c {
        let first = line.split_whitespace().next().unwrap();
        assert!(["changes", "replaces", "shows"].contains(&first), "{line}");
        assert!(
            !line.starts_with("changes replaces") && !line.starts_with("changes shows"),
            "{line}"
        );
    }
}

#[test]
fn a_look_says_which_animations_its_effects_draw() {
    let m = Manifest::parse(
        "[look]\nid = \"v\"\nname = \"V\"\nversion = \"1.0.0\"\nkind = \"style\"\n[effects.close]\nshader = \"builtin:dissolve-close\"\n[effects.workspace]\nshader = \"builtin:glide\"\n",
    )
    .unwrap();
    let c = changes(&m);
    assert!(c.contains(&"changes the window animations".to_owned()), "{c:?}");
    assert!(
        c.contains(&"draws windows closing, switching workspace with shaders of its own".to_owned()),
        "{c:?}"
    );
}

#[test]
fn a_look_recommends_plugins_and_nothing_more() {
    let m = Manifest::parse(
        "[look]\nid = \"dusk\"\nname = \"Dusk\"\nversion = \"1.0.0\"\nkind = \"style\"\n[[recommend]]\nplugin = \"weather\"\nwhy = \"the panel has room for it\"\n",
    )
    .unwrap();
    assert_eq!(m.recommend[0].plugin, "weather");
    let bad = Manifest::parse(
        "[look]\nid = \"dusk\"\nname = \"Dusk\"\nversion = \"1.0.0\"\nkind = \"style\"\n[[recommend]]\nplugin = \"weather\"\nenable = true\n",
    );
    assert!(bad.is_err());
}

#[test]
fn a_look_s_options_are_the_schema_plugins_use() {
    let m = Manifest::parse(&parts_manifest(
        "[options.task_titles]\nkind = \"toggle\"\nlabel = \"Titles on task buttons\"\ndefault = true\n\
         [options.position]\nkind = \"choice\"\nlabel = \"Position\"\ndefault = \"bottom\"\n\
         choices = [{ value = \"bottom\", label = \"Bottom\" }, { value = \"top\", label = \"Top\" }]\n\
         [options.height]\nkind = \"number\"\nlabel = \"Height\"\nmin = 28\nmax = 64\nunit = \"px\"\ndefault = 44\n",
    ))
    .unwrap();
    assert_eq!(m.options.len(), 3);
    assert_eq!(m.options["task_titles"].default, toml::Value::Boolean(true));
    assert_eq!(m.options["position"].kind, crate::options::OptionKind::Choice);
    assert_eq!(m.options["height"].kind, crate::options::OptionKind::Number);
    // The checks are options.rs's own, as for a plugin.
    for (extra, why) in [
        (
            "[options.Glass]\nkind = \"toggle\"\nlabel = \"x\"\ndefault = true\n",
            "a name",
        ),
        (
            "[options.glass]\nkind = \"toggle\"\nlabel = \"\"\ndefault = true\n",
            "label",
        ),
        (
            "[options.glass]\nkind = \"toggle\"\nlabel = \"x\"\ndefault = \"yes\"\n",
            "default",
        ),
        (
            "[options.glass]\nkind = \"wheel\"\nlabel = \"x\"\ndefault = true\n",
            "unknown variant",
        ),
        ("[options.glass]\nlabel = \"x\"\ndefault = true\n", "kind"),
        (
            "[options.h]\nkind = \"number\"\nlabel = \"x\"\nmin = 0\nmax = 2\ndefault = 3\n",
            "0 to 2",
        ),
    ] {
        let e = Manifest::parse(&parts_manifest(extra)).unwrap_err();
        assert!(e.contains(why), "{extra}: {e}");
    }
    let many: String = (0..=crate::options::MAX_OPTIONS)
        .map(|i| format!("[options.o{i}]\nkind = \"toggle\"\nlabel = \"x\"\ndefault = false\n"))
        .collect();
    assert!(Manifest::parse(&parts_manifest(&many)).unwrap_err().contains("at most"));
    let style = format!("{STYLE}\n[options.glass]\nkind = \"toggle\"\nlabel = \"x\"\ndefault = false\n");
    assert!(
        Manifest::parse(&style)
            .unwrap_err()
            .contains("style look without [effects] has no [options]")
    );
    // Its own effects read them.
    let with_effects = format!(
        "{STYLE}\n[options.speed]\nkind = \"slider\"\nlabel = \"Speed\"\nmin = 1\nmax = 4\nstep = 1\ndefault = 2\n\
         [effects.open]\nshader = \"builtin:scale-fade-open\"\nparams = [\"option:speed\"]\n"
    );
    Manifest::parse(&with_effects).unwrap();
}

#[test]
fn victi_toml_keeps_each_look_s_options() {
    use crate::options::{Owner, values_in};
    let c = crate::load_str::<crate::SharedConfig>(
        Path::new("victi.toml"),
        "[look]\nid = \"victi-planum\"\n[look.options.victi-planum]\ntask_titles = false\nheight = 300\n",
    )
    .unwrap();
    let m = Manifest::parse(&parts_manifest(
        "[options.task_titles]\nkind = \"toggle\"\nlabel = \"x\"\ndefault = true\n\
         [options.pager]\nkind = \"toggle\"\nlabel = \"x\"\ndefault = true\n\
         [options.height]\nkind = \"number\"\nlabel = \"x\"\nmin = 28\nmax = 64\ndefault = 44\n",
    ))
    .unwrap();
    let v = values_in(&c, &Owner::Look("victi-planum".into()), &m.options);
    assert_eq!(v["task_titles"], toml::Value::Boolean(false));
    assert_eq!(v["pager"], toml::Value::Boolean(true));
    // A value that does not fit has the default.
    assert_eq!(v["height"], toml::Value::Integer(44));
    let other = values_in(&c, &Owner::Look("other".into()), &m.options);
    assert_eq!(other["task_titles"], toml::Value::Boolean(true));
}

#[test]
fn a_parts_look_declares_places_for_its_parts_only() {
    const SCENE: &str = "scene Bar {\n    permissions { services: \"clock\" }\n}\n";
    let root = tempfile::tempdir().unwrap();
    let d = parts_dir(root.path(), "", SCENE, "");
    let places = r#"
format = 1
[[place]]
id = "panel"
part = "bar"
label = "Panel"
takes = ["block"]
default = ["clock"]
[[item]]
id = "clock"
part = "bar"
label = "Clock"
kind = "block"
"#;
    write(&d, "places.toml", places.as_bytes());
    let m = Manifest::parse(&parts_manifest("")).unwrap();
    check_dir(&d, &m).unwrap();
    // A part it does not replace.
    write(&d, "places.toml", places.replace("\"bar\"", "\"launcher\"").as_bytes());
    let e = check_dir(&d, &m).unwrap_err();
    assert!(e.contains("does not replace the part \"launcher\""), "{e}");
    // The lock's corners are never places.
    write(&d, "places.toml", places.replace("\"bar\"", "\"lock\"").as_bytes());
    let e = check_dir(&d, &m).unwrap_err();
    assert!(e.contains("never arranged"), "{e}");
    // The privacy indicator, declared hideable.
    let weak = format!(
        "{places}\n[[item]]\nid = \"capture\"\npart = \"bar\"\nlabel = \"Sharing\"\nkind = \"block\"\nhideable = true\n"
    );
    write(&d, "places.toml", weak.as_bytes());
    let e = check_dir(&d, &m).unwrap_err();
    assert!(e.contains("no look may declare it hideable"), "{e}");
    // An extension point's file must be there.
    let ext = format!(
        "{places}\n[[extension]]\nid = \"clock\"\npart = \"bar\"\nlabel = \"Clock\"\nfile = \"bar/ext/clock.scn\"\ncomponent = \"Clock\"\ninputs = [\"w: number\"]\nversion = 1\nwidth = 80\nheight = 30\n"
    );
    write(&d, "places.toml", ext.as_bytes());
    let e = check_dir(&d, &m).unwrap_err();
    assert!(e.contains("is not in the look"), "{e}");
    write(
        &d,
        "bar/ext/clock.scn",
        b"library Ext {\n    component Clock(w: number) {\n    }\n}\n",
    );
    check_dir(&d, &m).unwrap();
    // A style look keeps VictiDE's places.
    let s = style_dir(root.path());
    write(&s, "places.toml", places.as_bytes());
    let e = check_dir(&s, &Manifest::parse(STYLE).unwrap()).unwrap_err();
    assert!(e.starts_with("places.toml:"), "{e}");
}
