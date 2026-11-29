//! `[frames]` and `[[frames.rules]]` in `metator.toml`, and the switcher and
//! overview actions added with them.

use std::path::{Path, PathBuf};

use victi_config::FrameButton::{Close, Maximize, Minimize};
use victi_config::*;

fn file(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/files")
        .join(name)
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
    assert!(
        e.to_string().starts_with(&format!("metator.toml:{line}:")),
        "{e}"
    );
}

fn buttons(src: &str) -> FrameButtons {
    good(&format!("[frames]\nbuttons = \"{src}\"\n"))
        .frames
        .buttons
}

#[test]
fn defaults() {
    let f = MetatorConfig::default().frames;
    assert!(f.enabled);
    assert_eq!(f.tiled, TiledFrame::Border);
    assert_eq!(f.title_height, 32);
    assert_eq!(
        f.buttons,
        FrameButtons {
            left: vec![],
            right: vec![Minimize, Maximize, Close]
        }
    );
    assert_eq!(f.buttons.to_string(), ":minimize,maximize,close");
    assert!(f.rules.is_empty());
    assert_eq!(f, FramesConfig::default());
    assert_eq!(good("").frames, f, "a missing [frames] is the defaults");
    assert_eq!(
        good("[frames]\n").frames,
        f,
        "an empty [frames] is the defaults"
    );
}

#[test]
fn defaults_file_has_the_frames_table() {
    assert!(MetatorConfig::DEFAULTS_TOML.contains("\n[frames]\n"));
    assert!(MetatorConfig::DEFAULTS_TOML.contains("# [[frames.rules]]"));
    assert_eq!(
        good(MetatorConfig::DEFAULTS_TOML).frames,
        FramesConfig::default()
    );
}

#[test]
fn good_file() {
    let c = load_file::<MetatorConfig>(&file("good-metator-frames.toml")).unwrap();
    let f = &c.frames;
    assert!(f.enabled);
    assert_eq!(f.tiled, TiledFrame::Title);
    assert_eq!(f.title_height, 28);
    assert_eq!(f.buttons.left, [Close]);
    assert_eq!(f.buttons.right, [Minimize, Maximize]);
    assert_eq!(
        f.buttons.to_string(),
        "close:minimize,maximize",
        "spaces are dropped"
    );
    assert_eq!(
        f.rules,
        [
            FrameRule {
                app_id: Some(Pattern::Glob("org.gnome.*".into())),
                title: Some(Pattern::Glob("*".into())),
                frame: false,
            },
            FrameRule {
                app_id: None,
                title: Some(Pattern::Regex("^Picture-in-Picture$".into())),
                frame: true,
            },
            FrameRule {
                app_id: Some(Pattern::Glob("org.gnome.Nautilus".into())),
                title: None,
                frame: true,
            },
        ]
    );
    // The rest of the file keeps its defaults.
    assert_eq!(c.bindings, MetatorConfig::default().bindings);
    assert!(c.rules.is_empty());
}

#[test]
fn a_full_file_round_trips() {
    let c = load_file::<MetatorConfig>(&file("good-metator-frames.toml")).unwrap();
    let text = toml::to_string(&c).unwrap();
    assert!(
        text.contains("buttons = \"close:minimize,maximize\""),
        "{text}"
    );
    assert_eq!(good(&text), c, "{text}");
    let d = MetatorConfig::default();
    assert_eq!(good(&toml::to_string(&d).unwrap()), d);
}

#[test]
fn enabled_and_tiled() {
    assert!(!good("[frames]\nenabled = false\n").frames.enabled);
    bad("[frames]\nenabled = \"no\"\n", 2, "invalid type");
    for (v, want) in [
        ("border", TiledFrame::Border),
        ("title", TiledFrame::Title),
        ("none", TiledFrame::None),
    ] {
        assert_eq!(
            good(&format!("[frames]\ntiled = \"{v}\"\n")).frames.tiled,
            want
        );
    }
    bad("[frames]\ntiled = \"full\"\n", 2, "unknown variant `full`");
    bad(
        "[frames]\ntiled = \"Border\"\n",
        2,
        "unknown variant `Border`",
    );
    bad("[frames]\ntiled = true\n", 2, "");
}

#[test]
fn title_height_has_a_range() {
    assert_eq!(
        good("[frames]\ntitle_height = 16\n").frames.title_height,
        16
    );
    assert_eq!(
        good("[frames]\ntitle_height = 96\n").frames.title_height,
        96
    );
    bad(
        "[frames]\ntitle_height = 15\n",
        2,
        "title_height must be between 16 and 96, found 15",
    );
    bad(
        "[frames]\ntitle_height = 97\n",
        2,
        "title_height must be between 16 and 96, found 97",
    );
    bad(
        "[frames]\ntitle_height = -32\n",
        2,
        "title_height must be between 16 and 96",
    );
    bad("[frames]\ntitle_height = 32.5\n", 2, "invalid type");
    bad("[frames]\ntitle_height = \"32\"\n", 2, "invalid type");
}

#[test]
fn buttons_parse() {
    assert_eq!(
        buttons(":minimize,maximize,close"),
        FrameButtons {
            left: vec![],
            right: vec![Minimize, Maximize, Close]
        }
    );
    assert_eq!(
        buttons("close,minimize:maximize"),
        FrameButtons {
            left: vec![Close, Minimize],
            right: vec![Maximize]
        }
    );
    assert_eq!(
        buttons("close:"),
        FrameButtons {
            left: vec![Close],
            right: vec![]
        }
    );
    assert_eq!(
        buttons(":"),
        FrameButtons::default(),
        "no buttons at all is allowed"
    );
    assert_eq!(buttons(" close , maximize : ").left, [Close, Maximize]);
    for src in [
        ":minimize,maximize,close",
        "close:",
        ":",
        "maximize,close:minimize",
    ] {
        let b: FrameButtons = src.parse().unwrap();
        assert_eq!(b.to_string(), src, "{src} is canonical");
    }
    let b = buttons("close:maximize");
    assert!(b.contains(Close) && b.contains(Maximize) && !b.contains(Minimize));
    for b in FrameButton::ALL {
        assert_eq!(b.name().parse::<FrameButton>(), Ok(b));
        assert_eq!(b.to_string(), b.name());
    }
}

#[test]
fn bad_buttons() {
    let b = |v: &str, text: &str| bad(&format!("[frames]\nbuttons = \"{v}\"\n"), 2, text);
    b(
        "minimize,maximize,close",
        "buttons \"minimize,maximize,close\" has no \":\" (expected LEFT:RIGHT",
    );
    b("", "has no \":\"");
    b(
        "close:minimize:maximize",
        "has more than one \":\" (expected LEFT:RIGHT)",
    );
    b(
        ":minimize,maximise",
        "unknown frame button \"maximise\" (known: close, maximize, minimize)",
    );
    b(":Close", "unknown frame button \"Close\"");
    b("menu:close", "unknown frame button \"menu\"");
    b(
        ":close,close",
        "frame button \"close\" is listed more than once in buttons \":close,close\"",
    );
    b(
        "close:minimize,close",
        "frame button \"close\" is listed more than once",
    );
    b(":close,", "has an empty name (a comma too many)");
    b(",close:", "has an empty name");
    b(":minimize,,close", "has an empty name");
    bad("[frames]\nbuttons = 3\n", 2, "invalid type");
    bad("[frames]\nbuttons = [\"close\"]\n", 2, "invalid type");
}

#[test]
fn frame_rules() {
    let c = good(
        "[[frames.rules]]\napp_id = \"a\"\nframe = true\n\n[[frames.rules]]\ntitle = \"/b$/\"\nframe = false\n",
    );
    assert_eq!(c.frames.rules.len(), 2);
    assert_eq!(c.frames.rules[0].app_id, Some(Pattern::Glob("a".into())));
    assert!(c.frames.rules[0].frame);
    assert_eq!(c.frames.rules[1].title, Some(Pattern::Regex("b$".into())));
    assert!(!c.frames.rules[1].frame);
    // [frames] and its rules together, either order; the rules do not reset the table.
    let c = good("[frames]\ntiled = \"none\"\n\n[[frames.rules]]\napp_id = \"*\"\nframe = true\n");
    assert_eq!(
        (c.frames.tiled, c.frames.rules.len()),
        (TiledFrame::None, 1)
    );
    // Frame rules and window rules are separate lists.
    let c = good("[[rules]]\napp_id = \"a\"\n[[frames.rules]]\napp_id = \"b\"\nframe = false\n");
    assert_eq!((c.rules.len(), c.frames.rules.len()), (1, 1));
}

#[test]
fn a_frame_rule_needs_a_matcher_and_a_frame() {
    bad(
        "[[frames.rules]]\nframe = true\n",
        1,
        "a [[frames.rules]] entry needs at least one of app_id or title (use app_id = \"*\" to match every window)",
    );
    bad(
        "[[frames.rules]]\napp_id = \"a\"\nframe = true\n\n[[frames.rules]]\nframe = false\n",
        5,
        "needs at least one of app_id or title",
    );
    // A window rule without a matcher is still reported as one.
    bad(
        "[[frames.rules]]\napp_id = \"a\"\nframe = true\n[[rules]]\nfloating = true\n",
        4,
        "a [[rules]] entry needs",
    );
    bad(
        "[[frames.rules]]\napp_id = \"a\"\n",
        1,
        "missing field `frame`",
    );
    bad(
        "[[frames.rules]]\napp_id = \"a\"\nframe = \"yes\"\n",
        3,
        "invalid type",
    );
}

#[test]
fn frame_rule_patterns_are_checked() {
    bad(
        "[[frames.rules]]\ntitle = \"//\"\nframe = true\n",
        2,
        "is empty",
    );
    bad(
        "[[frames.rules]]\napp_id = '/foo\\/'\nframe = true\n",
        2,
        "lone backslash",
    );
    bad("[[frames.rules]]\napp_id = 3\nframe = true\n", 2, "string");
}

#[test]
fn unknown_frame_keys_are_errors() {
    bad(
        "[frames]\ntitle-height = 32\n",
        2,
        "unknown field `title-height`",
    );
    bad("[frames]\nheight = 32\n", 2, "unknown field `height`");
    bad(
        "[[frames.rules]]\napp_id = \"a\"\nframe = true\nfloating = true\n",
        4,
        "unknown field `floating`",
    );
    bad(
        "[[frames.rules]]\napp-id = \"a\"\nframe = true\n",
        2,
        "unknown field `app-id`",
    );
    bad("[frame]\nenabled = true\n", 1, "unknown field `frame`");
}

#[test]
fn bad_files_report_the_line() {
    let e = |name: &str, line: usize, text: &str| {
        let err = load_file::<MetatorConfig>(&file(name)).expect_err(name);
        assert_eq!(err.line, Some(line), "{name}: {err}");
        assert!(err.message.contains(text), "{name}: {err}");
        assert!(
            err.to_string().contains(&format!("{name}:{line}:")),
            "{err}"
        );
    };
    e(
        "bad-metator-frames-buttons.toml",
        4,
        "frame button \"close\" is listed more than once",
    );
    e(
        "bad-metator-frames-rule-no-matcher.toml",
        7,
        "a [[frames.rules]] entry needs at least one of app_id or title",
    );
    e(
        "bad-metator-frames-title-height.toml",
        5,
        "title_height must be between 16 and 96, found 120",
    );
}

// ------------------------------------------------ switcher and overview ---

#[test]
fn the_switcher_and_overview_actions_load() {
    let c = load_file::<MetatorConfig>(&file("good-metator-switcher.toml")).unwrap();
    let got: Vec<(String, &Action)> = c
        .bindings
        .iter()
        .map(|b| (b.chord.to_string(), &b.action))
        .collect();
    assert_eq!(
        got,
        [
            ("Alt+Tab".to_owned(), &Action::SwitcherNext),
            ("Alt+Shift+Tab".to_owned(), &Action::SwitcherPrevious),
            ("Super+grave".to_owned(), &Action::ToggleOverview),
        ]
    );
    let text = toml::to_string(&c).unwrap();
    for name in ["switcher-next", "switcher-previous", "toggle-overview"] {
        assert!(text.contains(&format!("action = \"{name}\"")), "{text}");
    }
    assert_eq!(good(&text), c);
}

#[test]
fn the_default_bindings_have_the_switcher_and_overview() {
    let d = MetatorConfig::default();
    let chord = |s: &str| s.parse::<Chord>().unwrap();
    assert_eq!(d.action_for(&chord("Alt+Tab")), Some(&Action::SwitcherNext));
    assert_eq!(
        d.action_for(&chord("Alt+Shift+Tab")),
        Some(&Action::SwitcherPrevious)
    );
    assert_eq!(
        d.action_for(&chord("Super+Tab")),
        Some(&Action::ToggleOverview)
    );
    let tab = chord("Alt+Tab");
    assert_eq!(tab.keysym(), 0xff09);
    assert!(tab.modifiers.has_alt() && !tab.modifiers.has_shift() && !tab.modifiers.has_super());
    assert!(
        MetatorConfig::DEFAULTS_TOML
            .contains("chord = \"Alt+Shift+Tab\"\naction = \"switcher-previous\"")
    );
}

#[test]
fn the_switcher_and_overview_take_no_argument() {
    bad(
        "[[bindings]]\nchord = \"Alt+Tab\"\naction = \"switcher-next\"\ncommand = [\"foot\"]\n",
        2,
        "only action \"spawn\" takes a command",
    );
    bad(
        "[[bindings]]\nchord = \"Super+Tab\"\naction = \"toggle-overview\"\nworkspace = 2\n",
        2,
        "only action \"focus-workspace\" takes a workspace",
    );
    bad(
        "[[bindings]]\nchord = \"Alt+Tab\"\naction = \"switcher\"\n",
        3,
        "unknown variant `switcher`",
    );
    bad(
        "[[bindings]]\nchord = \"Alt+Tab\"\naction = \"switcher_next\"\n",
        3,
        "unknown variant `switcher_next`",
    );
    bad(
        "[[bindings]]\nchord = \"Alt+Tab\"\naction = \"switcher-next\"\n[[bindings]]\nchord = \"alt+tab\"\naction = \"switcher-previous\"\n",
        5,
        "chord \"Alt+Tab\" is bound more than once",
    );
}
