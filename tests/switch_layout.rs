//! `switch-layout` in `[[bindings]]`: the keyboard's next layout, or one by
//! number (`keyboard_layout`).

use std::path::{Path, PathBuf};

use victi_config::*;

fn file(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/files").join(name)
}

fn load(src: &str) -> Result<MetatorConfig, ConfigError> {
    load_str::<MetatorConfig>(Path::new("metator.toml"), src)
}

fn good(src: &str) -> MetatorConfig {
    load(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

/// `src` must be rejected at `line` with a message containing `text`.
fn bad(src: &str, line: usize, text: &str) {
    let e = load(src).expect_err(src);
    assert_eq!(e.line, Some(line), "{src}: {e}");
    assert!(e.message.contains(text), "{src}: {e}");
}

fn binding(extra: &str) -> String {
    format!("[[bindings]]\nchord = \"Super+G\"\n{extra}\n")
}

fn action(src: &str) -> Action {
    good(src).bindings[0].action.clone()
}

#[test]
fn switch_layout_goes_to_the_next_layout_by_default() {
    let next = Action::SwitchKeyboardLayout {
        to: KeyboardLayout::Next,
    };
    assert_eq!(action(&binding("action = \"switch-layout\"")), next);
    assert_eq!(
        action(&binding("action = \"switch-layout\"\nkeyboard_layout = \"next\"")),
        next
    );
}

#[test]
fn switch_layout_takes_a_number_from_0() {
    for n in [0, 1, 3] {
        assert_eq!(
            action(&binding(&format!("action = \"switch-layout\"\nkeyboard_layout = {n}"))),
            Action::SwitchKeyboardLayout {
                to: KeyboardLayout::Index(n)
            }
        );
    }
    bad(
        &binding("action = \"switch-layout\"\nkeyboard_layout = -1"),
        4,
        "found -1",
    );
    bad(
        &binding("action = \"switch-layout\"\nkeyboard_layout = 4294967296"),
        4,
        "must fit in 32 bits",
    );
    bad(
        &binding("action = \"switch-layout\"\nkeyboard_layout = \"previous\""),
        4,
        "\"next\" or a layout's number from 0, found \"previous\"",
    );
    bad(&binding("action = \"switch-layout\"\nkeyboard_layout = 1.5"), 4, "");
}

#[test]
fn only_switch_layout_takes_a_keyboard_layout() {
    bad(
        &binding("action = \"next-layout\"\nkeyboard_layout = 1"),
        2,
        "only action \"switch-layout\" takes a keyboard_layout",
    );
    bad(
        &binding("action = \"set-layout\"\nlayout = \"grid\"\nkeyboard_layout = \"next\""),
        2,
        "only action \"switch-layout\" takes a keyboard_layout",
    );
    // And switch-layout takes none of the other actions' arguments.
    bad(
        &binding("action = \"switch-layout\"\nlayout = \"grid\""),
        2,
        "only action \"set-layout\" takes a layout",
    );
    bad(
        &binding("action = \"switch-layout\"\ncommand = [\"foot\"]"),
        2,
        "only action \"spawn\" takes a command",
    );
    bad(
        &binding("action = \"switch-layout\"\nworkspace = 1"),
        2,
        "only action \"focus-workspace\" takes a workspace",
    );
}

#[test]
fn switch_layout_round_trips() {
    for extra in ["", "keyboard_layout = \"next\"", "keyboard_layout = 2"] {
        let c = good(&binding(&format!("action = \"switch-layout\"\n{extra}")));
        let text = toml::to_string(&c).unwrap();
        assert!(text.contains("action = \"switch-layout\""), "{text}");
        assert_eq!(good(&text), c, "{text}");
    }
    let c = good(&binding("action = \"switch-layout\"\nkeyboard_layout = 2"));
    assert!(toml::to_string(&c).unwrap().contains("keyboard_layout = 2"));
    // `next` is what the key left out means: not written.
    let c = good(&binding("action = \"switch-layout\""));
    assert!(!toml::to_string(&c).unwrap().contains("keyboard_layout"));
}

/// xkb options already switch layouts: no default chord.
#[test]
fn switch_layout_has_no_default_chord() {
    let d = MetatorConfig::default();
    assert!(
        !d.bindings
            .iter()
            .any(|b| matches!(b.action, Action::SwitchKeyboardLayout { .. }))
    );
    let defaults = <MetatorConfig as ConfigFile>::DEFAULTS_TOML;
    assert!(defaults.contains("switch-layout"), "the defaults file names the action");
    assert!(defaults.contains("keyboard_layout"));
}

#[test]
fn the_files_check() {
    let c = load_file::<MetatorConfig>(&file("good-metator-switch-layout.toml")).unwrap();
    assert_eq!(c.bindings.len(), 4);
    assert_eq!(
        c.bindings[2].action,
        Action::SwitchKeyboardLayout {
            to: KeyboardLayout::Index(0)
        }
    );
    let e = load_file::<MetatorConfig>(&file("bad-metator-switch-layout.toml")).unwrap_err();
    assert_eq!(e.line, Some(4), "{e}");
}

/// Files written before the action existed load as they did.
#[test]
fn older_files_still_load() {
    for name in [
        "good-metator.toml",
        "good-metator-new-actions.toml",
        "good-metator-layout.toml",
        "good-metator-switcher.toml",
    ] {
        load_file::<MetatorConfig>(&file(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
}
