use std::path::{Path, PathBuf};

use victi_config::*;

fn file(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/files").join(name)
}

fn err<T: ConfigFile>(name: &str) -> ConfigError {
    match load_file::<T>(&file(name)) {
        Ok(_) => panic!("{name} should not load"),
        Err(e) => e,
    }
}

fn expect<T: ConfigFile>(name: &str, line: usize, text: &str) {
    let e = err::<T>(name);
    assert_eq!(e.line, Some(line), "{name}: {e}");
    assert!(e.message.contains(text), "{name}: {e}");
    assert!(e.to_string().contains(&format!("{name}:{line}:")), "{e}");
}

#[test]
fn defaults_files_equal_defaults_in_code() {
    let s: SharedConfig = load_str(Path::new("victi.toml"), SharedConfig::DEFAULTS_TOML).unwrap();
    assert_eq!(s, SharedConfig::default());
    let m: MetatorConfig = load_str(Path::new("metator.toml"), MetatorConfig::DEFAULTS_TOML).unwrap();
    assert_eq!(m, MetatorConfig::default());
    let l: LimenConfig = load_str(Path::new("limen.toml"), LimenConfig::DEFAULTS_TOML).unwrap();
    assert_eq!(l, LimenConfig::default());
    let h: ShellConfig = load_str(Path::new("shell.toml"), ShellConfig::DEFAULTS_TOML).unwrap();
    assert_eq!(h, ShellConfig::default());
}

#[test]
fn missing_file_is_defaults() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(load_dir::<SharedConfig>(d.path()).unwrap(), SharedConfig::default());
    assert_eq!(load_dir::<MetatorConfig>(d.path()).unwrap(), MetatorConfig::default());
    assert_eq!(load_dir::<LimenConfig>(d.path()).unwrap(), LimenConfig::default());
    assert_eq!(load_dir::<ShellConfig>(d.path()).unwrap(), ShellConfig::default());
}

#[test]
fn empty_file_is_defaults() {
    let c: MetatorConfig = load_str(Path::new("m.toml"), "").unwrap();
    assert_eq!(c, MetatorConfig::default());
}

#[test]
fn good_shared_layers_over_defaults() {
    let c = load_file::<SharedConfig>(&file("good-victi.toml")).unwrap();
    assert_eq!(c.appearance.scheme, Scheme::Light);
    assert_eq!(c.appearance.accent, Color::rgb(0xff, 0x88, 0x00));
    assert_eq!(c.appearance.font, "Cantarell");
    assert_eq!(c.appearance.font_size, 13.0);
    assert!(c.appearance.reduced_motion);
    assert!(!c.appearance.high_contrast, "unset key keeps its default");
}

#[test]
fn good_metator() {
    let c = load_file::<MetatorConfig>(&file("good-metator.toml")).unwrap();
    assert_eq!(c.mode, Mode::Stacking);
    assert_eq!(c.columns.default_width, 0.66);
    assert_eq!(c.columns.gap, 4.0);
    assert_eq!(c.columns.outer_gap, 8.0);
    assert_eq!(c.bindings.len(), 2);
    let chord: Chord = "Shift+Super+Return".parse().unwrap();
    assert_eq!(
        c.action_for(&chord),
        Some(&Action::Spawn {
            command: vec!["foot".into(), "-e".into(), "fish".into()]
        })
    );
}

#[test]
fn the_new_column_workspace_and_output_actions_load() {
    let c = load_file::<MetatorConfig>(&file("good-metator-new-actions.toml")).unwrap();
    let got: Vec<&Action> = c.bindings.iter().map(|b| &b.action).collect();
    assert_eq!(
        got,
        [
            &Action::ConsumeIntoColumnLeft,
            &Action::ConsumeIntoColumnRight,
            &Action::ExpelFromColumn,
            &Action::GrowColumn,
            &Action::ShrinkColumn,
            &Action::MoveWindowToWorkspaceUp,
            &Action::MoveWindowToWorkspaceDown,
            &Action::FocusOutputLeft,
            &Action::FocusOutputRight,
        ]
    );
}

#[test]
fn the_default_bindings_are_all_distinct_and_cover_every_action() {
    let d = MetatorConfig::default();
    let mut chords: Vec<String> = d.bindings.iter().map(|b| b.chord.to_string()).collect();
    chords.sort();
    chords.dedup();
    assert_eq!(chords.len(), d.bindings.len());
    let text = toml::to_string(&d).unwrap();
    for name in [
        "consume-into-column-left",
        "consume-into-column-right",
        "expel-from-column",
        "grow-column",
        "shrink-column",
        "move-window-to-workspace-up",
        "move-window-to-workspace-down",
        "focus-output-left",
        "focus-output-right",
        "toggle-maximize",
        "toggle-fullscreen",
        "move-window-to-output-left",
        "move-window-to-output-right",
        "focus-workspace",
        "switcher-next",
        "switcher-previous",
        "toggle-overview",
    ] {
        assert!(text.contains(&format!("\"{name}\"")), "{name} has a default binding");
    }
}

#[test]
fn keysyms() {
    let sym = |s: &str| s.parse::<Chord>().unwrap().keysym();
    for (key, want) in [
        ("a", 0x61),
        ("Q", 0x71),
        ("z", 0x7a),
        ("0", 0x30),
        ("9", 0x39),
        ("Return", 0xff0d),
        ("Escape", 0xff1b),
        ("Tab", 0xff09),
        ("space", 0x20),
        ("BackSpace", 0xff08),
        ("Delete", 0xffff),
        ("Insert", 0xff63),
        ("Left", 0xff51),
        ("Up", 0xff52),
        ("Right", 0xff53),
        ("Down", 0xff54),
        ("Page_Up", 0xff55),
        ("Page_Down", 0xff56),
        ("Home", 0xff50),
        ("End", 0xff57),
        ("F1", 0xffbe),
        ("f12", 0xffc9),
        ("F24", 0xffd5),
        ("comma", 0x2c),
        ("period", 0x2e),
        ("minus", 0x2d),
        ("equal", 0x3d),
        ("plus", 0x2b),
        ("slash", 0x2f),
        ("backslash", 0x5c),
        ("semicolon", 0x3b),
        ("apostrophe", 0x27),
        ("grave", 0x60),
        ("bracketleft", 0x5b),
        ("bracketright", 0x5d),
        ("Print", 0xff61),
        ("XF86AudioMute", 0x1008ff12),
        ("XF86MonBrightnessUp", 0x1008ff02),
    ] {
        assert_eq!(sym(&format!("Super+{key}")), want, "{key}");
    }
    // Modifiers do not change the keysym.
    assert_eq!(sym("Super+Shift+q"), sym("q"));
    // A hand-built chord with an unknown key has no symbol.
    let bogus = Chord {
        modifiers: Modifiers::NONE,
        key: "Banana".into(),
    };
    assert_eq!(bogus.keysym(), 0);
}

#[test]
fn modifier_accessors() {
    let m = "Super+Alt+x".parse::<Chord>().unwrap().modifiers;
    assert!(m.has_super() && m.has_alt() && !m.has_ctrl() && !m.has_shift());
}

#[test]
fn chords() {
    let c: Chord = "Super+Shift+Return".parse().unwrap();
    assert_eq!(c.to_string(), "Super+Shift+Return");
    assert_eq!("ctrl+alt+f5".parse::<Chord>().unwrap().to_string(), "Ctrl+Alt+F5");
    assert_eq!("F11".parse::<Chord>().unwrap().modifiers, Modifiers::NONE);
    for bad in [
        "",
        "Super+",
        "Super+Super+Q",
        "Meta+Q",
        "Super+F0",
        "Super+F25",
        "Super+Qq",
    ] {
        assert!(bad.parse::<Chord>().is_err(), "{bad}");
    }
}

#[test]
fn bad_files_report_the_line() {
    expect::<SharedConfig>("bad-victi-typo-key.toml", 5, "unknown field `acent`");
    expect::<SharedConfig>("bad-victi-colour.toml", 5, "#rrggbb");
    expect::<SharedConfig>("bad-victi-scheme.toml", 4, "unknown variant `grey`");
    expect::<SharedConfig>("bad-victi-font-size.toml", 5, "between 6 and 96");
    expect::<SharedConfig>("bad-syntax.toml", 3, "");
    expect::<MetatorConfig>("bad-metator-modifier.toml", 8, "unknown modifier \"Hyper\"");
    expect::<MetatorConfig>("bad-metator-key.toml", 4, "unknown key name \"Banana\"");
    expect::<MetatorConfig>("bad-metator-action.toml", 5, "unknown variant `explode`");
    expect::<MetatorConfig>(
        "bad-metator-action-near-miss.toml",
        5,
        "unknown variant `consume-column-left`",
    );
    expect::<MetatorConfig>("bad-metator-spawn-no-command.toml", 8, "needs a non-empty command");
    expect::<MetatorConfig>("bad-metator-duplicate.toml", 12, "bound more than once");
    expect::<MetatorConfig>("bad-metator-width.toml", 4, "between 0.1 and 1");
    expect::<MetatorConfig>("bad-metator-binding-typo.toml", 6, "unknown field `comand`");
}

#[test]
fn syntax_error_kind() {
    assert_eq!(err::<SharedConfig>("bad-syntax.toml").kind, ErrorKind::Syntax);
}

#[test]
fn newer_version_is_a_clear_error() {
    let e = err::<SharedConfig>("bad-version-newer.toml");
    assert_eq!(e.kind, ErrorKind::UnsupportedVersion { found: 2, supported: 1 });
    assert_eq!(e.line, Some(1));
    assert!(e.message.contains("update VictiDE"), "{e}");
}

#[test]
fn version_below_one_cannot_be_migrated() {
    let e = err::<SharedConfig>("bad-version-zero.toml");
    assert_eq!(e.kind, ErrorKind::Migration);
    assert_eq!(e.line, Some(1));
}

#[test]
fn migration_chain_is_empty_for_now() {
    assert_eq!(victi_config::migrate::STEPS.len() as u32 + 1, CURRENT_VERSION);
}

#[test]
fn serialised_values_round_trip() {
    let m = MetatorConfig::default();
    let text = toml::to_string(&m).unwrap();
    assert_eq!(load_str::<MetatorConfig>(Path::new("m.toml"), &text).unwrap(), m);
    let s = SharedConfig::default();
    let text = toml::to_string(&s).unwrap();
    assert_eq!(load_str::<SharedConfig>(Path::new("s.toml"), &text).unwrap(), s);
}

#[test]
fn the_default_bindings_include_the_shell_and_the_lock() {
    let d = MetatorConfig::default();
    let spawn = |chord: &str| -> Vec<String> {
        let chord: Chord = chord.parse().unwrap();
        match &d.bindings.iter().find(|b| b.chord == chord).unwrap().action {
            Action::Spawn { command } => command.clone(),
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(spawn("Super+D"), ["victi-shell", "msg", "launcher", "toggle"]);
    assert_eq!(spawn("Super+L"), ["victi-lock"]);
    assert_eq!(spawn("Super+N"), ["victi-shell", "msg", "notifications", "centre"]);
    assert_eq!(spawn("Super+B"), ["victi-shell", "msg", "bar", "focus"]);
    // The default terminal (xdg-terminals.list), through the shell.
    assert_eq!(spawn("Super+Return"), ["victi-shell", "terminal"]);
}

#[test]
fn the_frames_palette_is_read_and_layered() {
    let c: SharedConfig = load_str(
        Path::new("victi.toml"),
        "[theme.palette]\nsurface = \"#101214\"\nborder_active = \"#ff8800\"\n",
    )
    .unwrap();
    let p = c.theme.palette;
    assert_eq!(p.surface, Some(Color::rgb(0x10, 0x12, 0x14)));
    assert_eq!(p.get("border_active"), Some(Color::rgb(0xff, 0x88, 0x00)));
    assert_eq!(p.text, None, "an unset colour takes the scheme's");
    // A pushed palette goes over the file's, colour by colour.
    let mut pushed = Palette::default();
    assert!(pushed.set("text", Some(Color::rgb(1, 2, 3))));
    assert!(pushed.set("surface", Some(Color::rgb(4, 5, 6))));
    assert!(!pushed.set("glow", None));
    let both = p.under(&pushed);
    assert_eq!(both.surface, Some(Color::rgb(4, 5, 6)));
    assert_eq!(both.text, Some(Color::rgb(1, 2, 3)));
    assert_eq!(both.border_active, Some(Color::rgb(0xff, 0x88, 0x00)));
    let e = load_str::<SharedConfig>(Path::new("victi.toml"), "[theme.palette]\nshadow = \"#000000\"\n").unwrap_err();
    assert_eq!(e.line, Some(2), "{e}");
    let e = load_str::<SharedConfig>(Path::new("victi.toml"), "[theme.palette]\ntext = \"white\"\n").unwrap_err();
    assert!(e.message.contains("#rrggbb"), "{e}");
}
