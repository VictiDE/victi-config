//! The key names a chord accepts, their keysyms, and the default bindings
//! of the shell's features.

use std::path::Path;

use victi_config::*;

fn sym(s: &str) -> u32 {
    s.parse::<Chord>().unwrap().keysym()
}

#[test]
fn the_media_and_system_keys_have_the_keysyms_of_xkbcommon() {
    // From xkbcommon-keysyms.h (XKB_KEY_*), not from memory.
    for (key, want) in [
        ("Print", 0xff61),
        ("Escape", 0xff1b),
        ("XF86AudioRaiseVolume", 0x1008ff13),
        ("XF86AudioLowerVolume", 0x1008ff11),
        ("XF86AudioMute", 0x1008ff12),
        ("XF86AudioMicMute", 0x1008ffb2),
        ("XF86MonBrightnessUp", 0x1008ff02),
        ("XF86MonBrightnessDown", 0x1008ff03),
        ("XF86AudioPlay", 0x1008ff14),
        ("XF86AudioPause", 0x1008ff31),
        ("XF86AudioNext", 0x1008ff17),
        ("XF86AudioPrev", 0x1008ff16),
        ("XF86AudioMedia", 0x1008ff32),
    ] {
        assert_eq!(sym(key), want, "{key}");
        assert_eq!(
            sym(&format!("Super+Shift+{key}")),
            want,
            "modifiers do not change {key}"
        );
        // Matched without regard to case, kept in the canonical spelling.
        let lower: Chord = key.to_ascii_lowercase().parse().unwrap();
        assert_eq!(lower.key, key);
        assert_eq!(lower.keysym(), want);
    }
}

#[test]
fn every_function_key_has_its_own_keysym() {
    // XKB_KEY_F1 is 0xffbe and F24 is 0xffd5 (xkbcommon-keysyms.h).
    for n in 1..=24u32 {
        assert_eq!(sym(&format!("F{n}")), 0xffbe + n - 1, "F{n}");
    }
    for bad in ["F0", "F25", "F01", "F100"] {
        assert!(bad.parse::<Chord>().is_err(), "{bad}");
    }
}

#[test]
fn the_accepted_names_are_listed_and_all_have_a_keysym() {
    let names: Vec<&str> = Chord::key_names().collect();
    for n in [
        "Return",
        "Escape",
        "Print",
        "XF86AudioMicMute",
        "XF86AudioPause",
        "Page_Up",
    ] {
        assert!(names.contains(&n), "{n}");
    }
    let mut seen = std::collections::HashSet::new();
    for n in &names {
        assert!(seen.insert(n.to_ascii_lowercase()), "{n} is listed twice");
        let c: Chord = n.parse().unwrap();
        assert_eq!(c.key, *n, "canonical spelling");
        assert_ne!(c.keysym(), 0, "{n}");
    }
}

#[test]
fn an_unknown_key_says_what_is_accepted() {
    let e = "Super+Banana".parse::<Chord>().unwrap_err();
    assert!(
        e.contains("unknown key name \"Banana\" in chord \"Super+Banana\""),
        "{e}"
    );
    assert!(
        e.contains("a letter, a digit, F1 to F24, or one of: Return, Escape"),
        "{e}"
    );
    for n in Chord::key_names() {
        assert!(e.contains(n), "{n} is in the message: {e}");
    }
    // A name of a key a keyboard has but this table does not.
    let e = "XF86Calculator".parse::<Chord>().unwrap_err();
    assert!(e.contains("XF86AudioMicMute"), "{e}");
}

#[test]
fn the_defaults_file_says_which_names_are_accepted() {
    let text = MetatorConfig::DEFAULTS_TOML;
    for n in Chord::key_names() {
        assert!(text.contains(n), "defaults/metator.toml lists {n}");
    }
    assert!(!text.contains("XKB-style"));
}

fn command_of(c: &MetatorConfig, chord: &str) -> Option<Vec<String>> {
    let chord: Chord = chord.parse().unwrap();
    c.bindings
        .iter()
        .find(|b| b.chord == chord)
        .and_then(|b| match &b.action {
            Action::Spawn { command } => Some(command.clone()),
            _ => None,
        })
}

#[test]
fn the_default_bindings_of_the_shells_features() {
    let d = MetatorConfig::default();
    for (chord, words) in [
        ("XF86AudioRaiseVolume", "osd volume up"),
        ("XF86AudioLowerVolume", "osd volume down"),
        ("XF86AudioMute", "osd volume mute"),
        ("XF86AudioMicMute", "osd mic mute"),
        ("XF86MonBrightnessUp", "osd brightness up"),
        ("XF86MonBrightnessDown", "osd brightness down"),
        ("Print", "screenshot region"),
        ("Shift+Print", "screenshot output"),
        ("Super+Shift+S", "screenshot region"),
        ("Super+Shift+W", "screenshot window"),
        ("Super+Escape", "session"),
        ("Super+V", "clipboard"),
        ("Super+Alt+M", "player toggle"),
        ("XF86AudioMedia", "player toggle"),
    ] {
        let mut want = vec!["victi-shell".to_owned(), "msg".to_owned()];
        want.extend(words.split(' ').map(str::to_owned));
        assert_eq!(command_of(&d, chord), Some(want), "{chord}");
    }
}

#[test]
fn the_new_default_chords_collide_with_nothing() {
    let d = MetatorConfig::default();
    let mut chords: Vec<String> = d.bindings.iter().map(|b| b.chord.to_string()).collect();
    let n = chords.len();
    chords.sort();
    chords.dedup();
    assert_eq!(chords.len(), n, "every default chord is used once");
    // The ones the shell's docs ask for were all free; the old ones are kept.
    for (chord, action) in [
        ("Super+S", Action::ToggleScratchpad),
        ("Super+W", Action::ToggleTabbedColumn),
        ("Super+Shift+Space", Action::NextLayout),
    ] {
        let c: Chord = chord.parse().unwrap();
        assert_eq!(
            d.bindings.iter().find(|b| b.chord == c).unwrap().action,
            action,
            "{chord}"
        );
    }
}

#[test]
fn the_defaults_file_and_the_code_agree_on_the_new_bindings() {
    let from_file: MetatorConfig = load_str(Path::new("metator.toml"), MetatorConfig::DEFAULTS_TOML).unwrap();
    assert_eq!(from_file.bindings, MetatorConfig::default().bindings);
    let text = toml::to_string(&MetatorConfig::default()).unwrap();
    let again: MetatorConfig = load_str(Path::new("metator.toml"), &text).unwrap();
    assert_eq!(again, MetatorConfig::default());
}

#[test]
fn a_duplicate_of_a_new_chord_is_reported() {
    let src = "[[bindings]]\nchord = \"Print\"\naction = \"spawn\"\ncommand = [\"a\"]\n\n[[bindings]]\nchord = \"print\"\naction = \"spawn\"\ncommand = [\"b\"]\n";
    let e = load_str::<MetatorConfig>(Path::new("metator.toml"), src).unwrap_err();
    assert_eq!(e.line, Some(7), "{e}");
    assert!(e.message.contains("Print"), "{e}");
}
