//! The three switches of a `[[bindings]]` entry: `repeat`,
//! `allow_when_locked` and `allow_inhibiting`, their defaults, and
//! `toggle-keyboard-shortcuts-inhibit`.

use std::path::Path;

use victi_config::*;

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

fn one(src: &str) -> Binding {
    good(src).bindings[0].clone()
}

fn spawn(chord: &str, command: &str) -> Binding {
    one(&format!(
        "[[bindings]]\nchord = \"{chord}\"\naction = \"spawn\"\ncommand = {command}\n"
    ))
}

fn of(d: &MetatorConfig, chord: &str) -> Binding {
    let chord: Chord = chord.parse().unwrap();
    d.bindings
        .iter()
        .find(|b| b.chord == chord)
        .unwrap_or_else(|| panic!("no default binding for {chord}"))
        .clone()
}

/// A file written before the switches existed loads, and its bindings get
/// the defaults of what they run.
#[test]
fn an_old_file_loads_and_gets_the_defaults() {
    let d = good(
        "version = 1\n\n\
         [[bindings]]\nchord = \"Super+Right\"\naction = \"focus-right\"\n\n\
         [[bindings]]\nchord = \"Super+Q\"\naction = \"close-window\"\n\n\
         [[bindings]]\nchord = \"XF86AudioRaiseVolume\"\naction = \"spawn\"\ncommand = [\"victi-shell\", \"msg\", \"osd\", \"volume\", \"up\"]\n\n\
         [[bindings]]\nchord = \"Super+L\"\naction = \"spawn\"\ncommand = [\"victi-lock\"]\n",
    );
    let right = of(&d, "Super+Right");
    assert!(right.repeat && !right.allow_when_locked && right.allow_inhibiting);
    let close = of(&d, "Super+Q");
    assert!(!close.repeat && !close.allow_when_locked && close.allow_inhibiting);
    let volume = of(&d, "XF86AudioRaiseVolume");
    assert!(volume.repeat && volume.allow_when_locked && volume.allow_inhibiting);
    let lock = of(&d, "Super+L");
    assert!(!lock.repeat && !lock.allow_when_locked && !lock.allow_inhibiting);
}

#[test]
fn the_default_list_has_the_expected_switches() {
    let d = MetatorConfig::default();
    // Held keys that step: they repeat.
    for chord in [
        "XF86AudioRaiseVolume",
        "XF86AudioLowerVolume",
        "XF86MonBrightnessUp",
        "XF86MonBrightnessDown",
        "Super+Left",
        "Super+Right",
        "Super+Up",
        "Super+Down",
        "Super+Shift+Left",
        "Super+Shift+Right",
        "Super+Shift+Up",
        "Super+Shift+Down",
        "Super+Page_Up",
        "Super+Page_Down",
        "Super+equal",
        "Super+minus",
        "Super+I",
        "Super+Shift+I",
    ] {
        assert!(of(&d, chord).repeat, "{chord} repeats");
    }
    // Toggles, closing, programs: once per press.
    for chord in [
        "Super+Q",
        "Super+F",
        "Super+Space",
        "Super+Tab",
        "Super+M",
        "Super+Return",
        "Super+D",
        "Super+L",
        "XF86AudioMute",
        "XF86AudioMicMute",
        "Print",
        "Super+1",
        "Super+R",
        "Super+Shift+Escape",
        "Alt+Tab",
    ] {
        assert!(!of(&d, chord).repeat, "{chord} does not repeat");
    }
    // At the lock screen: the sound and the backlight, nothing else.
    let when_locked: Vec<String> = d
        .bindings
        .iter()
        .filter(|b| b.allow_when_locked)
        .map(|b| b.chord.to_string())
        .collect();
    assert_eq!(
        when_locked,
        [
            "XF86AudioRaiseVolume",
            "XF86AudioLowerVolume",
            "XF86AudioMute",
            "XF86AudioMicMute",
            "XF86MonBrightnessUp",
            "XF86MonBrightnessDown",
        ]
    );
    // Always the window manager's, even over a virtual machine.
    let always: Vec<String> = d
        .bindings
        .iter()
        .filter(|b| !b.allow_inhibiting)
        .map(|b| b.chord.to_string())
        .collect();
    assert_eq!(always, ["Super+L", "Super+Escape", "Super+Shift+Escape"]);
    assert_eq!(
        of(&d, "Super+Shift+Escape").action,
        Action::ToggleKeyboardShortcutsInhibit
    );
}

#[test]
fn written_switches_win_over_the_defaults() {
    let b = one(
        "[[bindings]]\nchord = \"Super+Right\"\naction = \"focus-right\"\nrepeat = false\nallow_inhibiting = false\n",
    );
    assert!(!b.repeat && !b.allow_inhibiting);
    let b = one("[[bindings]]\nchord = \"Super+Q\"\naction = \"close-window\"\nrepeat = true\n");
    assert!(b.repeat);
    let b = one(
        "[[bindings]]\nchord = \"XF86AudioMute\"\naction = \"spawn\"\ncommand = [\"victi-shell\", \"msg\", \"osd\", \"volume\", \"mute\"]\nallow_when_locked = false\n",
    );
    assert!(!b.allow_when_locked);
    // An arbitrary program at the lock screen only when written.
    let b = one(
        "[[bindings]]\nchord = \"Super+Alt+S\"\naction = \"spawn\"\ncommand = [\"orca\"]\nallow_when_locked = true\n",
    );
    assert!(b.allow_when_locked);
}

#[test]
fn programs_are_allowed_at_the_lock_screen_only_when_known_or_written() {
    let osd = |words: &str| {
        let list: Vec<String> = words.split(' ').map(|w| format!("\"{w}\"")).collect();
        spawn("Super+G", &format!("[\"victi-shell\", \"msg\", {}]", list.join(", "))).allow_when_locked
    };
    assert!(osd("osd volume up"));
    assert!(osd("osd volume down"));
    assert!(osd("osd volume mute"));
    assert!(osd("osd mic mute"));
    assert!(osd("osd microphone mute"));
    assert!(osd("osd brightness up"));
    assert!(osd("osd brightness down"));
    assert!(!osd("launcher toggle"));
    assert!(!osd("session"));
    assert!(!osd("screenshot output"));
    assert!(!osd("osd flash"));

    assert!(spawn("XF86AudioPlay", "[\"playerctl\", \"play-pause\"]").allow_when_locked);
    assert!(spawn("XF86AudioNext", "[\"playerctl\", \"next\"]").allow_when_locked);
    assert!(spawn("XF86AudioPrev", "[\"playerctl\", \"--all-players\", \"previous\"]").allow_when_locked);
    assert!(!spawn("XF86AudioPlay", "[\"playerctl\", \"open\", \"file:///x\"]").allow_when_locked);
    assert!(!spawn("XF86AudioPlay", "[\"sh\", \"-c\", \"playerctl play-pause\"]").allow_when_locked);
    assert!(!spawn("XF86AudioPlay", "[\"foot\"]").allow_when_locked);
    // The key alone allows nothing.
    assert!(!spawn("XF86AudioRaiseVolume", "[\"foot\"]").allow_when_locked);

    let layout = one("[[bindings]]\nchord = \"Super+Space\"\naction = \"switch-layout\"\n");
    assert!(layout.allow_when_locked && !layout.repeat);
}

#[test]
fn the_volume_keys_repeat_whatever_they_run() {
    let b = spawn(
        "XF86AudioRaiseVolume",
        "[\"wpctl\", \"set-volume\", \"@DEFAULT_AUDIO_SINK@\", \"5%+\"]",
    );
    assert!(b.repeat && !b.allow_when_locked);
    let b = spawn(
        "Super+F12",
        "[\"victi-shell\", \"msg\", \"osd\", \"brightness\", \"up\"]",
    );
    assert!(b.repeat && b.allow_when_locked);
    let b = spawn(
        "XF86AudioMute",
        "[\"victi-shell\", \"msg\", \"osd\", \"volume\", \"mute\"]",
    );
    assert!(!b.repeat);
}

#[test]
fn the_lock_and_the_session_menu_are_never_inhibited() {
    assert!(!spawn("Super+L", "[\"victi-lock\"]").allow_inhibiting);
    assert!(!spawn("Super+L", "[\"/usr/bin/victi-lock\"]").allow_inhibiting);
    assert!(!spawn("Super+Escape", "[\"victi-shell\", \"msg\", \"session\", \"open\"]").allow_inhibiting);
    // The launcher belongs to the virtual machine while it has the keys.
    assert!(spawn("Super+D", "[\"victi-shell\", \"msg\", \"launcher\", \"toggle\"]").allow_inhibiting);
    let toggle = one("[[bindings]]\nchord = \"Super+Shift+Escape\"\naction = \"toggle-keyboard-shortcuts-inhibit\"\n");
    assert!(!toggle.allow_inhibiting && !toggle.allow_when_locked && !toggle.repeat);
}

#[test]
fn allow_when_locked_is_refused_on_window_actions() {
    for action in [
        "close-window",
        "focus-left",
        "toggle-fullscreen",
        "toggle-keyboard-shortcuts-inhibit",
    ] {
        bad(
            &format!(
                "version = 1\n\n[[bindings]]\nchord = \"Super+G\"\naction = \"{action}\"\nallow_when_locked = true\n"
            ),
            4,
            "allow_when_locked is only for \"spawn\" and \"switch-layout\"",
        );
    }
    // Written false is no harm.
    good("[[bindings]]\nchord = \"Super+Q\"\naction = \"close-window\"\nallow_when_locked = false\n");
}

#[test]
fn the_way_out_cannot_be_inhibited() {
    bad(
        "[[bindings]]\nchord = \"Super+Shift+Escape\"\naction = \"toggle-keyboard-shortcuts-inhibit\"\nallow_inhibiting = true\n",
        2,
        "cannot have allow_inhibiting = true",
    );
}

#[test]
fn a_switch_must_be_a_boolean_and_spelt_right() {
    bad(
        "[[bindings]]\nchord = \"Super+Q\"\naction = \"close-window\"\nrepeat = \"yes\"\n",
        4,
        "",
    );
    bad(
        "[[bindings]]\nchord = \"Super+Q\"\naction = \"close-window\"\nrepeats = true\n",
        4,
        "unknown field `repeats`",
    );
}

/// Written back, a binding keeps only the switches that differ from its
/// defaults, and reads back the same.
#[test]
fn switches_round_trip() {
    let d = MetatorConfig::default();
    let text = toml::to_string(&d).unwrap();
    assert!(!text.contains("repeat"), "defaults are not written");
    assert!(!text.contains("allow_"), "defaults are not written");
    let mut changed = d.clone();
    changed.bindings[0].repeat = !changed.bindings[0].repeat;
    let last = changed.bindings.len() - 2;
    changed.bindings[last].allow_inhibiting = !changed.bindings[last].allow_inhibiting;
    let text = toml::to_string(&changed).unwrap();
    assert_eq!(text.matches("repeat =").count(), 1, "{text}");
    assert_eq!(text.matches("allow_inhibiting =").count(), 1, "{text}");
    let again: MetatorConfig = load(&text).unwrap();
    assert_eq!(again, changed);
}

#[test]
fn binding_new_gives_the_defaults() {
    let chord: Chord = "XF86MonBrightnessDown".parse().unwrap();
    let b = Binding::new(
        chord.clone(),
        Action::Spawn {
            command: vec![
                "victi-shell".into(),
                "msg".into(),
                "osd".into(),
                "brightness".into(),
                "down".into(),
            ],
        },
    );
    assert!(b.repeat && b.allow_when_locked && b.allow_inhibiting);
    assert!(Binding::may_work_when_locked(&b.action));
    assert!(!Binding::may_work_when_locked(&Action::CloseWindow));
    assert!(Binding::default_repeat(&chord, &Action::CloseWindow));
}

/// The strip's verbs (the scrolling columns work) that take one step and go on at the end
/// repeat like the steps they extend; those that go to an end, a number or
/// set a size do not; a width or height changed by so much does.
#[test]
fn the_strip_s_steps_repeat_and_its_jumps_do_not() {
    let action = |a: &str, extra: &str| {
        one(&format!(
            "[[bindings]]\nchord = \"Super+F9\"\naction = \"{a}\"\n{extra}"
        ))
    };
    for a in [
        "focus-column-right-or-first",
        "focus-column-left-or-last",
        "focus-left-or-output",
        "focus-down-or-output",
        "focus-up-or-workspace",
        "focus-down-or-left",
        "focus-up-or-bottom",
        "move-window-down-or-to-workspace-down",
        "move-column-right-or-to-output-right",
        "move-workspace-up",
    ] {
        assert!(action(a, "").repeat, "{a}");
    }
    for a in [
        "focus-column-first",
        "focus-column-last",
        "move-column-to-first",
        "focus-window-previous",
        "switch-focus-floating-tiling",
        "consume-or-expel-left",
        "centre-visible-columns",
        "expand-column-to-available-width",
        "focus-output-next",
    ] {
        assert!(!action(a, "").repeat, "{a}");
    }
    assert!(action("set-column-width", "width = \"+10%\"\n").repeat);
    assert!(action("set-window-height", "height = \"-5%\"\n").repeat);
    assert!(!action("set-column-width", "width = \"50%\"\n").repeat);
    assert!(!action("move-window-to-workspace", "workspace = 3\n").repeat);
    // Written back, the defaults stay out of the file.
    let b = action("focus-left-or-output", "");
    let text = toml::to_string(&MetatorConfig {
        bindings: vec![b],
        ..MetatorConfig::default()
    })
    .unwrap();
    assert!(!text.contains("repeat"), "{text}");
}
