//! The strip's, the outputs' and the floating windows' actions of
//! `[[bindings]]` (`focus-column-first`, `move-window-to-workspace`,
//! `set-column-width`, ...), their arguments, their default chords, and
//! `[columns] centre_single`.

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

fn binding(extra: &str) -> String {
    format!("[[bindings]]\nchord = \"Super+G\"\n{extra}\n")
}

fn action(src: &str) -> Action {
    good(src).bindings[0].action.clone()
}

/// Every name without an argument, and what it parses to.
const SIMPLE: &[(&str, Action)] = &[
    ("focus-column-first", Action::FocusColumnFirst),
    ("focus-column-last", Action::FocusColumnLast),
    ("focus-column-right-or-first", Action::FocusColumnRightOrFirst),
    ("focus-column-left-or-last", Action::FocusColumnLeftOrLast),
    ("focus-left-or-output", Action::FocusLeftOrOutput),
    ("focus-right-or-output", Action::FocusRightOrOutput),
    ("focus-up-or-output", Action::FocusUpOrOutput),
    ("focus-down-or-output", Action::FocusDownOrOutput),
    ("focus-up-or-workspace", Action::FocusUpOrWorkspace),
    ("focus-down-or-workspace", Action::FocusDownOrWorkspace),
    ("focus-down-or-left", Action::FocusDownOrLeft),
    ("focus-down-or-right", Action::FocusDownOrRight),
    ("focus-up-or-left", Action::FocusUpOrLeft),
    ("focus-up-or-right", Action::FocusUpOrRight),
    ("focus-down-or-top", Action::FocusDownOrTop),
    ("focus-up-or-bottom", Action::FocusUpOrBottom),
    ("focus-window-top", Action::FocusWindowTop),
    ("focus-window-bottom", Action::FocusWindowBottom),
    ("focus-window-previous", Action::FocusWindowPrevious),
    ("focus-floating", Action::FocusFloating),
    ("focus-tiling", Action::FocusTiling),
    ("switch-focus-floating-tiling", Action::SwitchFocusFloatingTiling),
    ("move-window-to-floating", Action::MoveWindowToFloating),
    ("move-window-to-tiling", Action::MoveWindowToTiling),
    ("move-column-to-first", Action::MoveColumnToFirst),
    ("move-column-to-last", Action::MoveColumnToLast),
    ("move-window-up-or-to-workspace-up", Action::MoveWindowUpOrToWorkspaceUp),
    (
        "move-window-down-or-to-workspace-down",
        Action::MoveWindowDownOrToWorkspaceDown,
    ),
    (
        "move-column-left-or-to-output-left",
        Action::MoveColumnLeftOrToOutputLeft,
    ),
    (
        "move-column-right-or-to-output-right",
        Action::MoveColumnRightOrToOutputRight,
    ),
    ("consume-or-expel-left", Action::ConsumeOrExpelLeft),
    ("consume-or-expel-right", Action::ConsumeOrExpelRight),
    ("centre-visible-columns", Action::CentreVisibleColumns),
    ("expand-column-to-available-width", Action::ExpandColumnToAvailableWidth),
    ("reset-window-height", Action::ResetWindowHeight),
    ("move-workspace-up", Action::MoveWorkspaceUp),
    ("move-workspace-down", Action::MoveWorkspaceDown),
    ("focus-output-up", Action::FocusOutputUp),
    ("focus-output-down", Action::FocusOutputDown),
    ("focus-output-next", Action::FocusOutputNext),
    ("focus-output-previous", Action::FocusOutputPrevious),
    ("move-window-to-output-up", Action::MoveWindowToOutputUp),
    ("move-window-to-output-down", Action::MoveWindowToOutputDown),
    ("move-window-to-output-next", Action::MoveWindowToOutputNext),
    ("move-window-to-output-previous", Action::MoveWindowToOutputPrevious),
    ("move-column-to-output-up", Action::MoveColumnToOutputUp),
    ("move-column-to-output-down", Action::MoveColumnToOutputDown),
    ("move-column-to-output-next", Action::MoveColumnToOutputNext),
    ("move-column-to-output-previous", Action::MoveColumnToOutputPrevious),
    ("move-workspace-to-output-up", Action::MoveWorkspaceToOutputUp),
    ("move-workspace-to-output-down", Action::MoveWorkspaceToOutputDown),
    ("move-workspace-to-output-next", Action::MoveWorkspaceToOutputNext),
    (
        "move-workspace-to-output-previous",
        Action::MoveWorkspaceToOutputPrevious,
    ),
];

#[test]
fn every_new_name_parses_and_is_written_back_the_same() {
    for (name, want) in SIMPLE {
        let src = binding(&format!("action = \"{name}\""));
        let c = good(&src);
        assert_eq!(&c.bindings[0].action, want, "{name}");
        let again = toml::to_string(&c).unwrap();
        assert!(again.contains(&format!("action = \"{name}\"")), "{name}: {again}");
        assert_eq!(good(&again), c, "{name}");
        // Listed for the reader of the defaults file.
        assert!(
            MetatorConfig::DEFAULTS_TOML.contains(name),
            "{name} in defaults/metator.toml"
        );
    }
    // An argument on one of them is an error.
    bad(
        &binding("action = \"focus-column-first\"\ncolumn = 2"),
        2,
        "only actions \"focus-column\" and \"move-column-to-index\" take a column",
    );
}

#[test]
fn columns_count_from_1() {
    assert_eq!(
        action(&binding("action = \"focus-column\"\ncolumn = 3")),
        Action::FocusColumn { column: 3 }
    );
    assert_eq!(
        action(&binding("action = \"move-column-to-index\"\ncolumn = 1")),
        Action::MoveColumnToIndex { column: 1 }
    );
    bad(
        &binding("action = \"focus-column\"\ncolumn = 0"),
        2,
        "column counts from 1",
    );
    bad(&binding("action = \"focus-column\""), 2, "needs column = N");
    bad(&binding("action = \"focus-column\"\ncolumn = -2"), 4, "");
}

#[test]
fn windows_and_columns_go_to_a_workspace_by_number_or_name() {
    assert_eq!(
        action(&binding("action = \"move-window-to-workspace\"\nworkspace = 4")),
        Action::MoveWindowToWorkspace { workspace: 4 }
    );
    assert_eq!(
        action(&binding("action = \"move-window-to-workspace\"\nworkspace = \"web\"")),
        Action::MoveWindowToWorkspaceNamed { name: "web".into() }
    );
    assert_eq!(
        action(&binding("action = \"move-column-to-workspace\"\nworkspace = 2")),
        Action::MoveColumnToWorkspace { workspace: 2 }
    );
    assert_eq!(
        action(&binding("action = \"move-column-to-workspace\"\nworkspace = \"mail\"")),
        Action::MoveColumnToWorkspaceNamed { name: "mail".into() }
    );
    assert_eq!(
        action(&binding("action = \"move-workspace-to-index\"\nworkspace = 1")),
        Action::MoveWorkspaceToIndex { workspace: 1 }
    );
    bad(
        &binding("action = \"move-workspace-to-index\"\nworkspace = \"web\""),
        2,
        "not a name",
    );
    bad(&binding("action = \"move-window-to-workspace\""), 2, "needs workspace");
    bad(
        &binding("action = \"close-window\"\nworkspace = 2"),
        2,
        "takes a workspace",
    );
    // Written back as they were read.
    for extra in [
        "action = \"move-window-to-workspace\"\nworkspace = \"web\"",
        "action = \"move-column-to-workspace\"\nworkspace = 7",
        "action = \"move-workspace-to-index\"\nworkspace = 3",
    ] {
        let c = good(&binding(extra));
        assert_eq!(good(&toml::to_string(&c).unwrap()), c, "{extra}");
    }
}

#[test]
fn outputs_by_connector_name() {
    for (name, want) in [
        ("focus-output", Action::FocusOutputNamed { output: "DP-1".into() }),
        (
            "move-window-to-output",
            Action::MoveWindowToOutputNamed { output: "DP-1".into() },
        ),
        (
            "move-column-to-output",
            Action::MoveColumnToOutputNamed { output: "DP-1".into() },
        ),
        (
            "move-workspace-to-output",
            Action::MoveWorkspaceToOutputNamed { output: "DP-1".into() },
        ),
    ] {
        let src = binding(&format!("action = \"{name}\"\noutput = \"DP-1\""));
        let c = good(&src);
        assert_eq!(c.bindings[0].action, want, "{name}");
        assert_eq!(good(&toml::to_string(&c).unwrap()), c, "{name}");
        bad(&binding(&format!("action = \"{name}\"")), 2, "needs output");
        bad(
            &binding(&format!("action = \"{name}\"\noutput = \" \"")),
            2,
            "must not be empty",
        );
    }
    bad(
        &binding("action = \"focus-left\"\noutput = \"DP-1\""),
        2,
        "take an output",
    );
}

#[test]
fn sizes_are_whole_percents_set_or_changed() {
    assert_eq!("50%".parse::<SizeChange>(), Ok(SizeChange::Set(50)));
    assert_eq!("+10%".parse::<SizeChange>(), Ok(SizeChange::Adjust(10)));
    assert_eq!("-5%".parse::<SizeChange>(), Ok(SizeChange::Adjust(-5)));
    assert_eq!("100%".parse::<SizeChange>(), Ok(SizeChange::Set(100)));
    for wrong in [
        "50", "0%", "101%", "+0%", "-101%", "%", "1.5%", "+-3%", "ten%", "800px", "",
    ] {
        assert!(wrong.parse::<SizeChange>().is_err(), "{wrong}");
    }
    assert_eq!(SizeChange::Set(50).to_string(), "50%");
    assert_eq!(SizeChange::Adjust(10).to_string(), "+10%");
    assert_eq!(SizeChange::Adjust(-10).to_string(), "-10%");
    assert_eq!(SizeChange::Adjust(-10).fraction(), -0.1);
    assert_eq!(
        action(&binding("action = \"set-column-width\"\nwidth = \"+10%\"")),
        Action::SetColumnWidth {
            width: SizeChange::Adjust(10)
        }
    );
    assert_eq!(
        action(&binding("action = \"set-window-height\"\nheight = \"30%\"")),
        Action::SetWindowHeight {
            height: SizeChange::Set(30)
        }
    );
    bad(&binding("action = \"set-column-width\""), 2, "needs width");
    bad(&binding("action = \"set-window-height\""), 2, "needs height");
    bad(
        &binding("action = \"set-column-width\"\nheight = \"5%\""),
        2,
        "takes a height",
    );
    bad(
        &binding("action = \"set-column-width\"\nwidth = \"800\""),
        4,
        "whole percent",
    );
    let c = good(&binding("action = \"set-window-height\"\nheight = \"-20%\""));
    assert_eq!(good(&toml::to_string(&c).unwrap()), c);
}

#[test]
fn the_new_default_chords() {
    let d = MetatorConfig::default();
    let bound = |chord: &str| {
        let c: Chord = chord.parse().unwrap();
        d.action_for(&c).cloned()
    };
    for (chord, want) in [
        ("Super+Home", Action::FocusColumnFirst),
        ("Super+End", Action::FocusColumnLast),
        ("Super+Ctrl+Home", Action::MoveColumnToFirst),
        ("Super+Ctrl+End", Action::MoveColumnToLast),
        ("Super+Ctrl+F", Action::ExpandColumnToAvailableWidth),
        ("Super+Ctrl+C", Action::CentreVisibleColumns),
        ("Super+Ctrl+R", Action::ResetWindowHeight),
        ("Super+Shift+V", Action::SwitchFocusFloatingTiling),
        ("Super+Shift+1", Action::MoveWindowToWorkspace { workspace: 1 }),
        ("Super+Shift+9", Action::MoveWindowToWorkspace { workspace: 9 }),
        ("Super+Ctrl+1", Action::MoveColumnToWorkspace { workspace: 1 }),
        ("Super+Ctrl+9", Action::MoveColumnToWorkspace { workspace: 9 }),
    ] {
        assert_eq!(bound(chord), Some(want), "{chord}");
    }
    // The old chords kept theirs.
    assert_eq!(bound("Super+C"), Some(Action::CentreColumn));
    assert_eq!(bound("Super+bracketleft"), Some(Action::ConsumeIntoColumnLeft));
    assert_eq!(bound("Super+F"), Some(Action::ToggleFloating));
    // The defaults file says the same as the code.
    let from_file = good(MetatorConfig::DEFAULTS_TOML);
    assert_eq!(from_file.bindings, d.bindings);
}

#[test]
fn a_lone_column_in_the_middle_is_off_by_default() {
    assert!(!MetatorConfig::default().columns.centre_single);
    assert!(good("[columns]\ncentre_single = true\n").columns.centre_single);
    assert!(!good(MetatorConfig::DEFAULTS_TOML).columns.centre_single);
    bad("[columns]\ncentre_single = 1\n", 2, "");
}
