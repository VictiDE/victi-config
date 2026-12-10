//! Window rules, focus options, pointer bindings and the actions added with
//! them, in `metator.toml`.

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
    assert!(e.to_string().starts_with(&format!("metator.toml:{line}:")), "{e}");
}

fn rule(body: &str) -> Rule {
    let c = good(&format!("[[rules]]\napp_id = \"x\"\n{body}\n"));
    assert_eq!(c.rules.len(), 1);
    c.rules.into_iter().next().unwrap()
}

#[test]
fn defaults() {
    let c = MetatorConfig::default();
    // The password managers' windows are secret; nothing else is set.
    assert_eq!(c.rules.len(), victi_config::SECRET_APPS.len());
    assert!(c.rules.iter().all(|r| r.secret == Some(true) && r.title.is_none()));
    assert!(
        c.rules
            .iter()
            .any(|r| r.app_id == Some(Pattern::Glob("org.keepassxc.KeePassXC".into())))
    );
    assert_eq!(
        c.focus,
        FocusConfig {
            follows_mouse: false,
            on_activation: Activation::Smart
        }
    );
    assert_eq!(
        c.pointer_bindings,
        [
            PointerBinding {
                chord: "Super+MouseLeft".parse().unwrap(),
                action: PointerAction::MoveWindow
            },
            PointerBinding {
                chord: "Super+MouseRight".parse().unwrap(),
                action: PointerAction::ResizeWindow
            },
        ]
    );
    assert_eq!(
        c.pointer_action_for(&"Super+MouseRight".parse().unwrap()),
        Some(PointerAction::ResizeWindow)
    );
    assert_eq!(c.pointer_action_for(&"MouseRight".parse().unwrap()), None);
}

#[test]
fn defaults_file_has_the_defaults_and_round_trips() {
    let c = good(MetatorConfig::DEFAULTS_TOML);
    assert_eq!(c, MetatorConfig::default());
    let text = toml::to_string(&c).unwrap();
    assert_eq!(good(&text), c);
}

#[test]
fn a_full_file_round_trips() {
    let c = load_file::<MetatorConfig>(&file("good-metator-rules.toml")).unwrap();
    let text = toml::to_string(&c).unwrap();
    assert_eq!(good(&text), c);
}

#[test]
fn good_file() {
    let c = load_file::<MetatorConfig>(&file("good-metator-rules.toml")).unwrap();
    assert_eq!(
        c.focus,
        FocusConfig {
            follows_mouse: true,
            on_activation: Activation::Urgent
        }
    );
    let pointer: Vec<String> = c.pointer_bindings.iter().map(|b| b.chord.to_string()).collect();
    assert_eq!(pointer, ["Alt+MouseLeft", "Alt+Shift+MouseRight", "MouseForward"]);
    assert_eq!(c.rules.len(), 3);
    let r = &c.rules[0];
    assert_eq!(r.app_id, Some(Pattern::Glob("org.gnome.*".into())));
    assert_eq!(r.title, Some(Pattern::Regex("Preferences$".into())));
    assert_eq!(r.floating, Some(true));
    assert_eq!(
        r.size,
        Some(WindowSize {
            width: 800,
            height: 600
        })
    );
    assert_eq!(r.position, Some(RulePosition::Centre));
    assert_eq!(r.workspace, Some(2));
    assert_eq!(r.output.as_deref(), Some("DP-1"));
    assert_eq!(r.column_width, Some(0.33));
    assert_eq!(
        (r.fullscreen, r.maximized, r.focus),
        (Some(false), Some(false), Some(true))
    );
    assert_eq!(r.opacity, Some(0.95));
    assert_eq!(c.rules[1].position, Some(RulePosition::At { x: 20, y: -10 }));
    assert_eq!(c.rules[1].app_id, None);
    assert_eq!(c.rules[2].opacity, Some(1.0), "an integer is a valid float");
    assert_eq!(c.rules[2].floating, None);
}

#[test]
fn rules_keep_their_order() {
    let c = good("[[rules]]\napp_id = \"a\"\n[[rules]]\napp_id = \"b\"\n[[rules]]\ntitle = \"c\"\n");
    let ids: Vec<_> = c.rules.iter().map(|r| r.app_id.clone()).collect();
    assert_eq!(
        ids,
        [Some(Pattern::Glob("a".into())), Some(Pattern::Glob("b".into())), None]
    );
}

#[test]
fn patterns() {
    for (src, want) in [
        ("firefox", Pattern::Glob("firefox".into())),
        ("org.gnome.*", Pattern::Glob("org.gnome.*".into())),
        ("a?c", Pattern::Glob("a?c".into())),
        ("*", Pattern::Glob("*".into())),
        ("", Pattern::Glob(String::new())),
        ("/", Pattern::Glob("/".into())),
        ("/usr/bin", Pattern::Glob("/usr/bin".into())),
        ("/^org\\.gnome\\./", Pattern::Regex("^org\\.gnome\\.".into())),
        ("/a\\\\/", Pattern::Regex("a\\\\".into())),
        ("/a/b/", Pattern::Regex("a/b".into())),
    ] {
        let p: Pattern = src.parse().unwrap_or_else(|e| panic!("{src}: {e}"));
        assert_eq!(p, want, "{src}");
        assert_eq!(p.source(), src, "{src} is kept as written");
    }
    for src in ["//", "/\\/"] {
        assert!(src.parse::<Pattern>().is_err(), "{src}");
    }
}

#[test]
fn bad_patterns_are_reported_at_their_line() {
    bad("[[rules]]\ntitle = \"//\"\n", 2, "is empty");
    bad("[[rules]]\napp_id = '/foo\\/'\n", 2, "lone backslash");
    bad("[[rules]]\napp_id = 3\n", 2, "string");
}

#[test]
fn every_rule_key_has_a_range() {
    assert_eq!(rule("column_width = 0.1").column_width, Some(0.1));
    assert_eq!(rule("column_width = 1").column_width, Some(1.0));
    bad(
        "[[rules]]\ntitle = \"x\"\ncolumn_width = 0.05\n",
        3,
        "between 0.1 and 1",
    );
    bad(
        "[[rules]]\ntitle = \"x\"\ncolumn_width = 1.01\n",
        3,
        "between 0.1 and 1",
    );
    bad("[[rules]]\ntitle = \"x\"\ncolumn_width = \"half\"\n", 3, "");

    assert_eq!(rule("opacity = 0").opacity, Some(0.0));
    assert_eq!(rule("opacity = 1.0").opacity, Some(1.0));
    bad("[[rules]]\ntitle = \"x\"\nopacity = 1.5\n", 3, "between 0 and 1");
    bad("[[rules]]\ntitle = \"x\"\nopacity = -0.1\n", 3, "between 0 and 1");

    assert_eq!(rule("workspace = 1").workspace, Some(1));
    bad("[[rules]]\ntitle = \"x\"\nworkspace = 0\n", 3, "counts from 1");
    bad("[[rules]]\ntitle = \"x\"\nworkspace = -2\n", 3, "counts from 1");
    bad("[[rules]]\ntitle = \"x\"\nworkspace = 1.5\n", 3, "");

    bad(
        "[[rules]]\ntitle = \"x\"\noutput = \"\"\n",
        3,
        "output must not be empty",
    );
}

#[test]
fn size_and_position() {
    assert_eq!(rule("size = [1, 1]").size, Some(WindowSize { width: 1, height: 1 }));
    for v in [
        "[0, 10]",
        "[10, 0]",
        "[-5, 10]",
        "[800]",
        "[1, 2, 3]",
        "[]",
        "\"big\"",
        "[1.5, 2]",
        "[3000000000, 4]",
    ] {
        bad(&format!("[[rules]]\ntitle = \"x\"\nsize = {v}\n"), 3, "");
    }
    bad("[[rules]]\ntitle = \"x\"\nsize = [0, 10]\n", 3, "two positive numbers");

    assert_eq!(rule("position = \"centre\"").position, Some(RulePosition::Centre));
    assert_eq!(
        rule("position = \"center\"").position,
        Some(RulePosition::Centre),
        "metator accepts both spellings"
    );
    assert_eq!(
        rule("position = [0, 0]").position,
        Some(RulePosition::At { x: 0, y: 0 })
    );
    assert_eq!(
        rule("position = [-4, 99]").position,
        Some(RulePosition::At { x: -4, y: 99 })
    );
    bad(
        "[[rules]]\ntitle = \"x\"\nposition = \"left\"\n",
        3,
        "expected \"centre\" or [x, y]",
    );
    bad("[[rules]]\ntitle = \"x\"\nposition = [1]\n", 3, "two numbers");
    bad("[[rules]]\ntitle = \"x\"\nposition = [1, 2, 3]\n", 3, "two numbers");
    bad(
        "[[rules]]\ntitle = \"x\"\nposition = [1, 3000000000]\n",
        3,
        "out of range",
    );
    bad("[[rules]]\ntitle = \"x\"\nposition = 5\n", 3, "");
}

#[test]
fn a_rule_needs_a_matcher() {
    bad(
        "[[rules]]\nfloating = true\n",
        1,
        "needs at least one of app_id or title",
    );
    bad(
        "[[rules]]\napp_id = \"a\"\n\n[[rules]]\nopacity = 0.5\n",
        4,
        "needs at least one",
    );
    good("[[rules]]\ntitle = \"a\"\n");
    good("[[rules]]\napp_id = \"*\"\nopacity = 0.5\n");
}

#[test]
fn unknown_rule_keys_are_errors() {
    bad(
        "[[rules]]\napp_id = \"a\"\ncolumn-width = 0.5\n",
        3,
        "unknown field `column-width`",
    );
    bad("[[rules]]\napp_id = \"a\"\nfloat = true\n", 3, "unknown field `float`");
    bad("[rules]\napp_id = \"a\"\n", 1, "");
}

#[test]
fn focus_options() {
    assert_eq!(good("").focus, FocusConfig::default());
    for (v, want) in [
        ("focus", Activation::Focus),
        ("smart", Activation::Smart),
        ("urgent", Activation::Urgent),
    ] {
        let c = good(&format!("[focus]\non_activation = \"{v}\"\n"));
        assert_eq!(c.focus.on_activation, want);
        assert!(!c.focus.follows_mouse);
    }
    assert!(good("[focus]\nfollows_mouse = true\n").focus.follows_mouse);
    bad("[focus]\non_activation = \"always\"\n", 2, "unknown variant `always`");
    bad("[focus]\nfollows_mouse = \"yes\"\n", 2, "");
    bad("[focus]\nfollows-mouse = true\n", 2, "unknown field `follows-mouse`");
}

#[test]
fn pointer_chords() {
    let c: PointerChord = "super+shift+mouseleft".parse().unwrap();
    assert_eq!(c.to_string(), "Super+Shift+MouseLeft");
    assert_eq!(c.button, PointerButton::Left);
    assert!(c.modifiers.has_super() && c.modifiers.has_shift() && !c.modifiers.has_alt());
    assert_eq!("MouseRight".parse::<PointerChord>().unwrap().modifiers, Modifiers::NONE);
    assert_eq!(
        "Alt+Ctrl+Shift+Super+MouseBack"
            .parse::<PointerChord>()
            .unwrap()
            .to_string(),
        "Super+Ctrl+Alt+Shift+MouseBack"
    );
    for bad in [
        "",
        "Super+",
        "Super+Left",
        "Super+Q",
        "Hyper+MouseLeft",
        "Super+Super+MouseLeft",
        "Mouse",
        "MouseLeft+Super",
        "Super+MouseLeft+MouseRight",
    ] {
        assert!(bad.parse::<PointerChord>().is_err(), "{bad}");
    }
    // Key chords and pointer chords are different things.
    assert!("Super+MouseLeft".parse::<Chord>().is_err());
}

#[test]
fn pointer_button_codes_are_linux_input_codes() {
    for (name, code) in [
        ("MouseLeft", 0x110),
        ("MouseRight", 0x111),
        ("MouseMiddle", 0x112),
        ("MouseBack", 0x113),
        ("MouseForward", 0x114),
    ] {
        let c: PointerChord = name.parse().unwrap();
        assert_eq!(c.button.code(), code, "{name}");
        assert_eq!(c.button.name(), name);
    }
}

#[test]
fn pointer_bindings_replace_the_defaults() {
    let c = good("[[pointer_bindings]]\nchord = \"Alt+MouseMiddle\"\naction = \"move-window\"\n");
    assert_eq!(c.pointer_bindings.len(), 1);
    assert_eq!(c.pointer_bindings[0].chord.to_string(), "Alt+MouseMiddle");
    // An empty list is allowed: no pointer bindings at all.
    assert!(good("pointer_bindings = []\n").pointer_bindings.is_empty());
}

#[test]
fn bad_pointer_bindings() {
    bad(
        "[[pointer_bindings]]\nchord = \"Super+Left\"\naction = \"move-window\"\n",
        2,
        "unknown button \"Left\"",
    );
    bad(
        "[[pointer_bindings]]\nchord = \"Hyper+MouseLeft\"\naction = \"move-window\"\n",
        2,
        "unknown modifier \"Hyper\"",
    );
    bad(
        "[[pointer_bindings]]\nchord = \"Super+Super+MouseLeft\"\naction = \"move-window\"\n",
        2,
        "repeated",
    );
    bad(
        "[[pointer_bindings]]\nchord = \"Super+MouseLeft\"\naction = \"drag\"\n",
        3,
        "unknown variant `drag`",
    );
    bad(
        "[[pointer_bindings]]\nchord = \"Super+MouseLeft\"\n",
        1,
        "missing field `action`",
    );
    bad(
        "[[pointer_bindings]]\nchord = \"Super+MouseLeft\"\naction = \"move-window\"\nbutton = 1\n",
        4,
        "unknown field `button`",
    );
    bad(
        "[[pointer-bindings]]\nchord = \"Super+MouseLeft\"\naction = \"move-window\"\n",
        1,
        "unknown field `pointer-bindings`",
    );
}

#[test]
fn a_pointer_chord_may_be_bound_once() {
    let src = "[[pointer_bindings]]\nchord = \"Super+MouseLeft\"\naction = \"move-window\"\n\n[[pointer_bindings]]\nchord = \"Super+MouseRight\"\naction = \"move-window\"\n\n[[pointer_bindings]]\nchord = \"super+mouseleft\"\naction = \"resize-window\"\n";
    bad(src, 10, "pointer chord \"Super+MouseLeft\" is bound more than once");
    // The same chord with another modifier set, or another button, is a different binding.
    good(
        "[[pointer_bindings]]\nchord = \"Super+MouseLeft\"\naction = \"move-window\"\n[[pointer_bindings]]\nchord = \"Super+Shift+MouseLeft\"\naction = \"resize-window\"\n",
    );
    // A key chord and a pointer chord never clash.
    good(
        "[[bindings]]\nchord = \"Super+Q\"\naction = \"close-window\"\n[[pointer_bindings]]\nchord = \"Super+MouseLeft\"\naction = \"move-window\"\n",
    );
}

#[test]
fn the_new_actions_load() {
    let c = load_file::<MetatorConfig>(&file("good-metator-rules.toml")).unwrap();
    let got: Vec<&Action> = c.bindings.iter().map(|b| &b.action).collect();
    assert_eq!(
        got,
        [
            &Action::ToggleMaximize,
            &Action::ToggleFullscreen,
            &Action::MoveWindowToOutputLeft,
            &Action::MoveWindowToOutputRight,
            &Action::FocusWorkspace { workspace: 3 },
        ]
    );
}

#[test]
fn focus_workspace_takes_a_number_from_one() {
    let b = |extra: &str| format!("[[bindings]]\nchord = \"Super+1\"\naction = \"focus-workspace\"\n{extra}\n");
    assert_eq!(
        good(&b("workspace = 12")).bindings[0].action,
        Action::FocusWorkspace { workspace: 12 }
    );
    bad(&b("workspace = 0"), 4, "counts from 1");
    bad(&b("workspace = \"2\""), 4, "");
    bad(&b(""), 2, "needs workspace = N");
    // Only focus-workspace takes a workspace, and only spawn a command.
    bad(
        "[[bindings]]\nchord = \"Super+1\"\naction = \"toggle-maximize\"\nworkspace = 2\n",
        2,
        "only action \"focus-workspace\" takes a workspace",
    );
    bad(
        "[[bindings]]\nchord = \"Super+1\"\naction = \"focus-workspace\"\nworkspace = 2\ncommand = [\"foot\"]\n",
        2,
        "only action \"spawn\" takes a command",
    );
}

#[test]
fn the_default_bindings_cover_the_new_actions() {
    let d = MetatorConfig::default();
    let chord = |s: &str| s.parse::<Chord>().unwrap();
    assert_eq!(d.action_for(&chord("Super+M")), Some(&Action::ToggleMaximize));
    assert_eq!(d.action_for(&chord("Super+Shift+F")), Some(&Action::ToggleFullscreen));
    assert_eq!(
        d.action_for(&chord("Super+Ctrl+Shift+Left")),
        Some(&Action::MoveWindowToOutputLeft)
    );
    assert_eq!(
        d.action_for(&chord("Super+Ctrl+Shift+Right")),
        Some(&Action::MoveWindowToOutputRight)
    );
    for n in 1..=9u32 {
        assert_eq!(
            d.action_for(&chord(&format!("Super+{n}"))),
            Some(&Action::FocusWorkspace { workspace: n })
        );
    }
    let mut chords: Vec<String> = d.bindings.iter().map(|b| b.chord.to_string()).collect();
    let n = chords.len();
    chords.sort();
    chords.dedup();
    assert_eq!(chords.len(), n, "no default chord is bound twice");
}

#[test]
fn bad_files_report_the_line() {
    let e = |name: &str, line: usize, text: &str| {
        let err = load_file::<MetatorConfig>(&file(name)).expect_err(name);
        assert_eq!(err.line, Some(line), "{name}: {err}");
        assert!(err.message.contains(text), "{name}: {err}");
        assert!(err.to_string().contains(&format!("{name}:{line}:")), "{err}");
    };
    e(
        "bad-metator-rule-no-matcher.toml",
        7,
        "needs at least one of app_id or title",
    );
    e("bad-metator-rule-regex.toml", 4, "is empty");
    e("bad-metator-rule-typo.toml", 5, "unknown field `column-width`");
    e("bad-metator-rule-opacity.toml", 5, "between 0 and 1");
    e("bad-metator-pointer-duplicate.toml", 12, "bound more than once");
    e("bad-metator-pointer-button.toml", 4, "unknown button");
    e("bad-metator-focus-activation.toml", 4, "unknown variant `always`");
    e("bad-metator-focus-workspace.toml", 4, "needs workspace = N");
}
