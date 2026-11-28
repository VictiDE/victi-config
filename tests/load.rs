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
    let m: MetatorConfig =
        load_str(Path::new("metator.toml"), MetatorConfig::DEFAULTS_TOML).unwrap();
    assert_eq!(m, MetatorConfig::default());
}

#[test]
fn missing_file_is_defaults() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(load_dir::<SharedConfig>(d.path()).unwrap(), SharedConfig::default());
    assert_eq!(load_dir::<MetatorConfig>(d.path()).unwrap(), MetatorConfig::default());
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
        Some(&Action::Spawn { command: vec!["foot".into(), "-e".into(), "fish".into()] })
    );
}

#[test]
fn chords() {
    let c: Chord = "Super+Shift+Return".parse().unwrap();
    assert_eq!(c.to_string(), "Super+Shift+Return");
    assert_eq!("ctrl+alt+f5".parse::<Chord>().unwrap().to_string(), "Ctrl+Alt+F5");
    assert_eq!("F11".parse::<Chord>().unwrap().modifiers, Modifiers::NONE);
    for bad in ["", "Super+", "Super+Super+Q", "Meta+Q", "Super+F0", "Super+F25", "Super+Qq"] {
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
