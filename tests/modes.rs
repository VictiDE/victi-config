//! The three modes of `metator.toml` (scrolling, tiling, stacking), and
//! files written before scrolling was a mode of its own: every one of them
//! keeps the meaning it had (`MetatorConfig::resolve`).

use std::path::{Path, PathBuf};

use victi_config::*;

fn file(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/files").join(name)
}

fn good(src: &str) -> MetatorConfig {
    load_str::<MetatorConfig>(Path::new("metator.toml"), src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

fn binding(extra: &str) -> String {
    format!("[[bindings]]\nchord = \"Super+G\"\n{extra}\n")
}

/// The defaults of 0.1.0, 0.2.3 and 0.2.4 (`git show REV:defaults/metator.toml`
/// at the victi-config revisions those packages were built from): mode
/// "tiling" with columns as the layout (0.1.0 has no `[layout]` at all).
const RELEASED: [&str; 3] = [
    "compat-0.1.0-metator.toml",
    "compat-0.2.3-metator.toml",
    "compat-0.2.4-metator.toml",
];

#[test]
fn the_defaults_of_every_release_mean_scrolling() {
    for name in RELEASED {
        let c = load_file::<MetatorConfig>(&file(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(c.mode, Mode::Scrolling, "{name}");
        assert_eq!(c.layout.default, LayoutKind::MasterStack, "{name}");
        assert_eq!(c.layout.cycle, LayoutKind::TILING, "{name}");
        assert!(!c.layout.cycle.contains(&LayoutKind::Columns), "{name}");
        // Every binding they had is there, toggle-mode on Super+Space.
        assert_eq!(
            c.action_for(&"Super+Space".parse().unwrap()),
            Some(&Action::ToggleMode),
            "{name}"
        );
        assert!(!c.notices.is_empty(), "{name}: the reading is said");
    }
}

#[test]
fn the_owners_file_means_scrolling_without_an_edit() {
    // 0.2.4's defaults with magnet = 20 (packaging/UPGRADE-next.md).
    let text = std::fs::read_to_string(file("compat-0.2.4-metator.toml"))
        .unwrap()
        .replace("magnet = 12", "magnet = 20");
    assert!(text.contains("magnet = 20"));
    let c = good(&text);
    assert_eq!(c.mode, Mode::Scrolling);
    assert_eq!(c.stacking.magnet, 20);
    assert_eq!(c.layout.default, LayoutKind::MasterStack);
    assert_eq!(c.layout.cycle, LayoutKind::TILING);
    assert_eq!(c.notices.len(), 3, "{:#?}", c.notices);
    // Apart from the mode's reading and the notices, the file is the new
    // defaults' with its own magnet.
    let mut expected = MetatorConfig::default();
    expected.stacking.magnet = 20;
    expected.notices = c.notices.clone();
    // The player's keys (Super+Alt+M, the media key) came after 0.2.4: its
    // file does not have them, and that is no change of the modes either.
    expected.bindings.retain(
        |b| !matches!(&b.action, Action::Spawn { command } if command.get(2).map(String::as_str) == Some("player")),
    );
    let mut c = c;
    // 0.2.4's terminal binding started foot; the defaults now start the
    // shell's terminal (a change of its own, not of the modes).
    for b in &mut c.bindings {
        if b.action
            == (Action::Spawn {
                command: vec!["foot".into()],
            })
        {
            b.action = Action::Spawn {
                command: vec!["victi-shell".into(), "terminal".into()],
            };
        }
    }
    assert_eq!(c, expected);
}

#[test]
fn every_old_combination_keeps_its_meaning() {
    use LayoutKind as K;
    use Mode as M;
    // (file, mode, tiling layout, notices)
    let table: &[(&str, M, K, usize)] = &[
        // Written before: tiling with columns is scrolling.
        ("mode = \"tiling\"\n", M::Scrolling, K::MasterStack, 1),
        (
            "mode = \"tiling\"\n[layout]\ndefault = \"columns\"\n",
            M::Scrolling,
            K::MasterStack,
            2,
        ),
        (
            "mode = \"tiling\"\n[layout]\ncycle = [\"grid\", \"columns\"]\n",
            M::Scrolling,
            K::MasterStack,
            2,
        ),
        // Tiling with another layout is tiling with that layout (the
        // user's live file after the Settings app wrote grid).
        (
            "mode = \"tiling\"\n[layout]\ndefault = \"grid\"\n",
            M::Tiling,
            K::Grid,
            0,
        ),
        (
            "mode = \"tiling\"\n[layout]\ndefault = \"monocle\"\ncycle = [\"columns\", \"monocle\"]\n",
            M::Tiling,
            K::Monocle,
            1,
        ),
        // No mode was tiling: with a tiling layout it still is.
        ("[layout]\ndefault = \"spiral\"\n", M::Tiling, K::Spiral, 1),
        ("[layout]\ndefault = \"columns\"\n", M::Scrolling, K::MasterStack, 1),
        ("", M::Scrolling, K::MasterStack, 0),
        // Stacking stays stacking, whatever the layout.
        ("mode = \"stacking\"\n", M::Stacking, K::MasterStack, 0),
        (
            "mode = \"stacking\"\n[layout]\ndefault = \"columns\"\n",
            M::Stacking,
            K::MasterStack,
            1,
        ),
        (
            "mode = \"stacking\"\n[layout]\ndefault = \"dwindle\"\n",
            M::Stacking,
            K::Dwindle,
            0,
        ),
        // Written now.
        ("mode = \"scrolling\"\n", M::Scrolling, K::MasterStack, 0),
        (
            "mode = \"scrolling\"\n[layout]\ndefault = \"grid\"\n",
            M::Scrolling,
            K::Grid,
            0,
        ),
        (
            "mode = \"tiling\"\n[layout]\ndefault = \"master-stack\"\n",
            M::Tiling,
            K::MasterStack,
            0,
        ),
    ];
    for &(src, mode, layout, notices) in table {
        let c = good(src);
        assert_eq!((c.mode, c.layout.default), (mode, layout), "{src}");
        assert_eq!(c.notices.len(), notices, "{src}: {:#?}", c.notices);
        assert!(c.layout.default.is_tiling(), "{src}");
        assert!(c.layout.cycle.iter().all(|k| k.is_tiling()), "{src}");
        // What is read is what a file written from it says, with nothing
        // left to read differently.
        let again = good(&toml::to_string(&c).unwrap());
        assert_eq!((again.mode, again.layout.default), (mode, layout), "{src}");
        assert!(again.notices.is_empty(), "{src}: {:?}", again.notices);
    }
}

#[test]
fn a_cycle_of_columns_alone_becomes_the_default_layout_alone() {
    let c = good("[layout]\ndefault = \"grid\"\ncycle = [\"columns\"]\n");
    assert_eq!(c.layout.cycle, [LayoutKind::Grid]);
    assert_eq!(c.mode, Mode::Tiling);
}

#[test]
fn rules_workspaces_and_set_layout_naming_columns_still_load() {
    let c = good(
        "[[rules]]\napp_id = \"foot\"\nlayout = \"columns\"\n\
         [[workspaces]]\nname = \"web\"\nlayout = \"columns\"\n\
         [[bindings]]\nchord = \"Super+G\"\naction = \"set-layout\"\nlayout = \"columns\"\n",
    );
    assert_eq!(c.rules[0].layout, Some(LayoutKind::Columns));
    assert_eq!(c.workspaces[0].layout, Some(LayoutKind::Columns));
    assert_eq!(
        c.bindings[0].action,
        Action::SetLayout {
            layout: LayoutKind::Columns
        }
    );
    assert!(c.notices.is_empty());
}

#[test]
fn set_mode_takes_a_mode() {
    for mode in Mode::ALL {
        let c = good(&binding(&format!("action = \"set-mode\"\nmode = \"{mode}\"")));
        assert_eq!(c.bindings[0].action, Action::SetMode { mode });
        let text = toml::to_string(&c).unwrap();
        assert!(text.contains(&format!("mode = \"{mode}\"")), "{text}");
        assert_eq!(good(&text).bindings, c.bindings);
    }
    let e = load_str::<MetatorConfig>(Path::new("metator.toml"), &binding("action = \"set-mode\"")).unwrap_err();
    assert!(e.message.contains("needs mode = \"scrolling\""), "{e}");
    let e = load_str::<MetatorConfig>(
        Path::new("metator.toml"),
        &binding("action = \"toggle-mode\"\nmode = \"tiling\""),
    )
    .unwrap_err();
    assert!(e.message.contains("only action \"set-mode\" takes a mode"), "{e}");
    let e = load_str::<MetatorConfig>(
        Path::new("metator.toml"),
        &binding("action = \"set-mode\"\nmode = \"columns\""),
    )
    .unwrap_err();
    assert!(e.message.contains("unknown variant `columns`"), "{e}");
    // A hot corner takes it too.
    let c = good("[[hot_corners.corner]]\ncorner = \"top-left\"\naction = \"set-mode\"\nmode = \"stacking\"\n");
    assert_eq!(
        c.hot_corners.corners[0].action,
        Action::SetMode { mode: Mode::Stacking }
    );
}

#[test]
fn the_modes_go_round_in_order() {
    assert_eq!(Mode::default(), Mode::Scrolling);
    assert_eq!(Mode::Scrolling.next(), Mode::Tiling);
    assert_eq!(Mode::Tiling.next(), Mode::Stacking);
    assert_eq!(Mode::Stacking.next(), Mode::Scrolling);
    assert_eq!(Mode::ALL.map(Mode::name), ["scrolling", "tiling", "stacking"]);
    let bad = load_str::<MetatorConfig>(Path::new("metator.toml"), "mode = \"columns\"\n").unwrap_err();
    assert!(bad.message.contains("unknown variant `columns`"), "{bad}");
}

#[test]
fn check_prints_how_an_old_file_is_read() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_victi-config"))
        .args(["check", file("compat-0.2.4-metator.toml").to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("compat-0.2.4-metator.toml: ok"), "{text}");
    assert!(text.contains("note: mode = \"tiling\""), "{text}");
    assert!(text.contains("note: [layout] cycle"), "{text}");
}
