//! `[layout]`, `[columns]` centre and presets, `[stacking]`, `[[workspaces]]`,
//! the new `[[rules]]` keys and the layout, column, snap, workspace and
//! scratchpad actions in `metator.toml`.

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

fn chord(s: &str) -> Chord {
    s.parse().unwrap()
}

fn binding(extra: &str) -> String {
    format!("[[bindings]]\nchord = \"Super+G\"\n{extra}\n")
}

#[test]
fn defaults() {
    let c = MetatorConfig::default();
    assert_eq!(c.mode, Mode::Scrolling);
    assert_eq!(c.layout.default, LayoutKind::MasterStack);
    assert_eq!(c.layout.cycle, LayoutKind::TILING);
    assert_eq!(
        c.layout.cycle.iter().map(|k| k.name()).collect::<Vec<_>>(),
        ["master-stack", "monocle", "grid", "spiral", "dwindle"]
    );
    assert!(c.notices.is_empty());
    assert_eq!(
        c.layout.master_stack,
        MasterStackConfig {
            ratio: 0.55,
            masters: 1,
            orientation: Orientation::Left
        }
    );
    assert_eq!(c.layout.spiral, SpiralConfig { ratio: 0.5 });
    assert_eq!(c.columns.centre, Centre::Never);
    assert_eq!(c.columns.presets, [1.0 / 3.0, 0.5, 2.0 / 3.0, 1.0]);
    assert_eq!(
        c.stacking,
        StackingConfig {
            snap: true,
            snap_edge: 8,
            snap_corner: 0.25,
            magnet: 12,
            remember: true,
            state_file: String::new(),
        }
    );
    assert_eq!(c.stacking.state_path(), None);
    assert!(c.workspaces.is_empty());
    for text in [
        "",
        "[layout]\n",
        "[stacking]\n",
        "[layout.master_stack]\n",
        "[layout.spiral]\n",
    ] {
        let g = good(text);
        assert_eq!(
            (g.layout, g.stacking),
            (c.layout.clone(), c.stacking.clone()),
            "{text:?}"
        );
    }
}

#[test]
fn the_defaults_file_has_the_new_tables_and_round_trips() {
    let text = MetatorConfig::DEFAULTS_TOML;
    for header in [
        "\n[layout]\n",
        "\n[layout.master_stack]\n",
        "\n[layout.spiral]\n",
        "\n[stacking]\n",
    ] {
        assert!(text.contains(header), "{header:?}");
    }
    assert!(text.contains("# [[workspaces]]"));
    let c = good(text);
    assert_eq!(c, MetatorConfig::default());
    assert_eq!(good(&toml::to_string(&c).unwrap()), c);
}

#[test]
fn a_full_file_loads_and_round_trips() {
    let c = load_file::<MetatorConfig>(&file("good-metator-layout.toml")).unwrap();
    assert_eq!(c.layout.default, LayoutKind::MasterStack);
    // "columns" in the cycle is accepted and left out, with a notice.
    assert_eq!(c.layout.cycle, [LayoutKind::MasterStack, LayoutKind::Monocle]);
    assert_eq!(c.notices.len(), 1, "{:?}", c.notices);
    assert!(c.notices[0].contains("cycle"), "{:?}", c.notices);
    assert_eq!(
        c.layout.master_stack,
        MasterStackConfig {
            ratio: 0.6,
            masters: 2,
            orientation: Orientation::Right
        }
    );
    assert_eq!(c.layout.spiral.ratio, 0.4);
    assert_eq!(c.columns.centre, Centre::OnOverflow);
    assert_eq!(c.columns.presets, [0.25, 0.5, 0.75]);
    // The rest of [columns] keeps its defaults.
    assert_eq!(c.columns.default_width, 0.5);
    assert!(!c.stacking.snap);
    assert_eq!((c.stacking.snap_edge, c.stacking.magnet), (12, 0));
    assert_eq!(c.stacking.snap_corner, 0.3);
    assert!(!c.stacking.remember);
    assert_eq!(
        c.workspaces,
        [
            WorkspaceConfig {
                name: "web".into(),
                output: Some("DP-1".into()),
                layout: Some(LayoutKind::Monocle)
            },
            WorkspaceConfig {
                name: "chat".into(),
                output: None,
                layout: None
            },
        ]
    );
    let r = &c.rules[0];
    assert_eq!(r.layout, Some(LayoutKind::Monocle));
    assert_eq!(r.always_on_top, Some(true));
    assert_eq!(r.all_workspaces, Some(true));
    assert_eq!(r.snap, Some(SnapZone::TopRight));
    let actions: Vec<&Action> = c.bindings.iter().map(|b| &b.action).collect();
    assert_eq!(
        actions,
        [
            &Action::SetLayout {
                layout: LayoutKind::Grid
            },
            &Action::FocusWorkspaceNamed { name: "web".into() },
            &Action::FocusWorkspace { workspace: 4 },
            &Action::SwapLeft,
            &Action::MoveColumnToOutputRight,
        ]
    );
    let text = toml::to_string(&c).unwrap();
    assert!(text.contains("workspace = \"web\""), "{text}");
    assert!(text.contains("layout = \"grid\""), "{text}");
    // Written back, it says what was read: nothing left to read otherwise.
    let again = good(&text);
    assert!(again.notices.is_empty(), "{:?}", again.notices);
    assert_eq!(
        MetatorConfig {
            notices: c.notices.clone(),
            ..again
        },
        c,
        "{text}"
    );
}

#[test]
fn layout_names_are_the_known_set() {
    for kind in LayoutKind::TILING {
        let c = good(&format!("[layout]\ndefault = \"{}\"\n", kind.name()));
        assert_eq!(c.layout.default, kind);
        assert_eq!(kind.to_string(), kind.name());
        assert!(kind.is_tiling());
    }
    // Columns are scrolling mode's: as a default it means scrolling at start
    // and master-stack in tiling mode.
    let c = good("[layout]\ndefault = \"columns\"\n");
    assert_eq!((c.mode, c.layout.default), (Mode::Scrolling, LayoutKind::MasterStack));
    assert!(!LayoutKind::Columns.is_tiling());
    bad("[layout]\ndefault = \"tiles\"\n", 2, "unknown variant `tiles`");
    bad("[layout]\ndefault = \"Columns\"\n", 2, "unknown variant `Columns`");
    bad(
        "[layout]\ndefault = \"master_stack\"\n",
        2,
        "unknown variant `master_stack`",
    );
    bad("[layout]\ndefault = 3\n", 2, "");
}

#[test]
fn the_cycle_is_not_empty_and_has_no_duplicates() {
    assert_eq!(good("[layout]\ncycle = [\"grid\"]\n").layout.cycle, [LayoutKind::Grid]);
    assert_eq!(
        good("[layout]\ncycle = [\"dwindle\", \"grid\"]\n").layout.cycle,
        [LayoutKind::Dwindle, LayoutKind::Grid],
        "the order is kept"
    );
    assert_eq!(
        good("[layout]\ncycle = [\"dwindle\", \"columns\"]\n").layout.cycle,
        [LayoutKind::Dwindle],
        "columns are left out"
    );
    bad("[layout]\ncycle = []\n", 2, "cycle must not be empty");
    bad(
        "[layout]\ncycle = [\"grid\", \"columns\", \"grid\"]\n",
        2,
        "layout \"grid\" is listed more than once in cycle",
    );
    bad("[layout]\ncycle = [\"grid\", \"flow\"]\n", 2, "unknown variant `flow`");
    bad("[layout]\ncycle = \"grid\"\n", 2, "");
}

#[test]
fn master_stack_and_spiral_parameters_have_ranges() {
    let ms = |extra: &str| good(&format!("[layout.master_stack]\n{extra}\n")).layout.master_stack;
    assert_eq!(ms("ratio = 0.1").ratio, 0.1);
    assert_eq!(ms("ratio = 0.9").ratio, 0.9);
    bad("[layout.master_stack]\nratio = 0.09\n", 2, "between 0.1 and 0.9");
    bad("[layout.master_stack]\nratio = 0.91\n", 2, "between 0.1 and 0.9");
    bad("[layout.master_stack]\nratio = \"half\"\n", 2, "");
    assert_eq!(ms("masters = 0").masters, 0);
    assert_eq!(ms("masters = 64").masters, 64);
    bad("[layout.master_stack]\nmasters = 65\n", 2, "between 0 and 64");
    bad("[layout.master_stack]\nmasters = -1\n", 2, "between 0 and 64");
    bad("[layout.master_stack]\nmasters = 1.5\n", 2, "");
    for (name, want) in [
        ("left", Orientation::Left),
        ("top", Orientation::Top),
        ("right", Orientation::Right),
        ("bottom", Orientation::Bottom),
    ] {
        assert_eq!(ms(&format!("orientation = \"{name}\"")).orientation, want);
    }
    bad(
        "[layout.master_stack]\norientation = \"middle\"\n",
        2,
        "unknown variant `middle`",
    );

    assert_eq!(good("[layout.spiral]\nratio = 0.9\n").layout.spiral.ratio, 0.9);
    bad("[layout.spiral]\nratio = 0.95\n", 2, "between 0.1 and 0.9");
    bad("[layout.spiral]\nratio = 0\n", 2, "between 0.1 and 0.9");
}

#[test]
fn unknown_keys_are_errors_in_the_new_tables() {
    bad("[layout]\nflavour = 1\n", 2, "unknown field `flavour`");
    bad("[layout.master_stack]\nratios = 0.5\n", 2, "unknown field `ratios`");
    bad("[layout.spiral]\nmasters = 1\n", 2, "unknown field `masters`");
    bad("[stacking]\nsnap-edge = 8\n", 2, "unknown field `snap-edge`");
    bad(
        "[[workspaces]]\nname = \"a\"\nlayouts = \"grid\"\n",
        3,
        "unknown field `layouts`",
    );
    bad("[columns]\npreset = [0.5]\n", 2, "unknown field `preset`");
}

#[test]
fn columns_centre_and_presets() {
    for (v, want) in [
        ("never", Centre::Never),
        ("always", Centre::Always),
        ("on-overflow", Centre::OnOverflow),
    ] {
        assert_eq!(good(&format!("[columns]\ncentre = \"{v}\"\n")).columns.centre, want);
    }
    bad("[columns]\ncentre = \"sometimes\"\n", 2, "unknown variant `sometimes`");
    bad(
        "[columns]\ncentre = \"on_overflow\"\n",
        2,
        "unknown variant `on_overflow`",
    );

    let presets = |v: &str| good(&format!("[columns]\npresets = {v}\n")).columns.presets;
    assert_eq!(presets("[1]"), [1.0]);
    assert_eq!(presets("[0.1, 1.0]"), [0.1, 1.0]);
    assert_eq!(presets("[0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8]").len(), 8);
    bad("[columns]\npresets = []\n", 2, "presets must not be empty");
    bad(
        "[columns]\npresets = [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9]\n",
        2,
        "at most 8 widths, found 9",
    );
    bad("[columns]\npresets = [0.05, 0.5]\n", 2, "between 0.1 and 1, found 0.05");
    bad("[columns]\npresets = [0.5, 1.01]\n", 2, "between 0.1 and 1, found 1.01");
    bad("[columns]\npresets = [0, 0.5]\n", 2, "between 0.1 and 1");
    bad("[columns]\npresets = [0.5, 0.5]\n", 2, "ascending");
    bad("[columns]\npresets = [0.5, 0.4]\n", 2, "found 0.4 after 0.5");
    bad("[columns]\npresets = [\"half\"]\n", 2, "");
    bad("[columns]\npresets = 0.5\n", 2, "");
}

#[test]
fn stacking_parameters_have_ranges() {
    let st = |extra: &str| good(&format!("[stacking]\n{extra}\n")).stacking;
    assert!(!st("snap = false").snap);
    assert!(!st("remember = false").remember);
    bad("[stacking]\nsnap = \"yes\"\n", 2, "");
    assert_eq!(st("snap_edge = 0").snap_edge, 0);
    assert_eq!(st("snap_edge = 256").snap_edge, 256);
    bad("[stacking]\nsnap_edge = 257\n", 2, "between 0 and 256");
    bad("[stacking]\nsnap_edge = -1\n", 2, "between 0 and 256");
    assert_eq!(st("snap_corner = 0").snap_corner, 0.0);
    assert_eq!(st("snap_corner = 0.5").snap_corner, 0.5);
    bad("[stacking]\nsnap_corner = 0.51\n", 2, "between 0 and 0.5");
    bad("[stacking]\nsnap_corner = -0.1\n", 2, "between 0 and 0.5");
    assert_eq!(st("magnet = 0").magnet, 0);
    assert_eq!(st("magnet = 256").magnet, 256);
    bad("[stacking]\nmagnet = 300\n", 2, "between 0 and 256");
    bad("[stacking]\nmagnet = 4.5\n", 2, "");
    bad("[stacking]\nstate_file = 5\n", 2, "");
}

#[test]
fn the_state_file_is_a_path_or_nothing() {
    let st = |v: &str| good(&format!("[stacking]\nstate_file = \"{v}\"\n")).stacking;
    assert_eq!(st("").state_path(), None);
    assert_eq!(st("   ").state_path(), None);
    assert_eq!(
        st("/var/lib/victi/windows.json").state_path(),
        Some(PathBuf::from("/var/lib/victi/windows.json"))
    );
    assert_eq!(
        st("rel/windows.json").state_path(),
        Some(PathBuf::from("rel/windows.json"))
    );
    // `~/` is the home directory (the test does not change HOME, which other
    // tests may read).
    if let Some(home) = std::env::var_os("HOME").filter(|h| !h.is_empty()) {
        assert_eq!(
            st("~/.local/state/w.json").state_path(),
            Some(PathBuf::from(home).join(".local/state/w.json"))
        );
    }
}

#[test]
fn named_workspaces() {
    let c = good(
        "[[workspaces]]\nname = \"web\"\n\n[[workspaces]]\nname = \"mail\"\noutput = \"HDMI-A-1\"\nlayout = \"grid\"\n",
    );
    assert_eq!(c.workspaces.len(), 2);
    assert_eq!(c.workspaces[0].name, "web");
    assert_eq!((c.workspaces[0].output.clone(), c.workspaces[0].layout), (None, None));
    assert_eq!(c.workspaces[1].name, "mail", "the order is kept");
    assert_eq!(c.workspaces[1].output.as_deref(), Some("HDMI-A-1"));
    assert_eq!(c.workspaces[1].layout, Some(LayoutKind::Grid));

    bad("[[workspaces]]\nname = \"\"\n", 2, "name must not be empty");
    bad("[[workspaces]]\nname = \"  \"\n", 2, "name must not be empty");
    bad("[[workspaces]]\nname = \"2\"\n", 2, "is a number");
    bad("[[workspaces]]\nname = 2\n", 2, "");
    bad("[[workspaces]]\nlayout = \"grid\"\n", 1, "missing field `name`");
    bad(
        "[[workspaces]]\nname = \"a\"\noutput = \"\"\n",
        3,
        "output must not be empty",
    );
    bad(
        "[[workspaces]]\nname = \"a\"\nlayout = \"floating\"\n",
        3,
        "unknown variant `floating`",
    );
    // A name that has digits and more is a word.
    assert_eq!(good("[[workspaces]]\nname = \"2fa\"\n").workspaces[0].name, "2fa");
}

#[test]
fn workspace_names_are_unique() {
    bad(
        "[[workspaces]]\nname = \"web\"\n\n[[workspaces]]\nname = \"web\"\n",
        5,
        "workspace name \"web\" is used more than once",
    );
    // At the second use, whatever comes before the name in its entry.
    bad(
        "[[workspaces]]\nname = \"a\"\n\n[[workspaces]]\nname = \"b\"\n\n[[workspaces]]\noutput = \"DP-1\"\nname = \"a\"\n",
        9,
        "used more than once",
    );
    good("[[workspaces]]\nname = \"web\"\n\n[[workspaces]]\nname = \"Web\"\n");
}

#[test]
fn the_new_rule_keys() {
    let rule = |body: &str| {
        let c = good(&format!("[[rules]]\napp_id = \"x\"\n{body}\n"));
        c.rules.into_iter().next().unwrap()
    };
    let r = rule("");
    assert_eq!(
        (r.layout, r.always_on_top, r.all_workspaces, r.snap),
        (None, None, None, None)
    );
    for kind in LayoutKind::ALL {
        assert_eq!(rule(&format!("layout = \"{}\"", kind.name())).layout, Some(kind));
    }
    assert_eq!(rule("always_on_top = false").always_on_top, Some(false));
    assert_eq!(rule("all_workspaces = true").all_workspaces, Some(true));
    for (name, zone) in [
        ("left", SnapZone::Left),
        ("right", SnapZone::Right),
        ("top-left", SnapZone::TopLeft),
        ("top-right", SnapZone::TopRight),
        ("bottom-left", SnapZone::BottomLeft),
        ("bottom-right", SnapZone::BottomRight),
        ("maximize", SnapZone::Maximize),
    ] {
        assert_eq!(rule(&format!("snap = \"{name}\"")).snap, Some(zone));
    }
    bad(
        "[[rules]]\napp_id = \"x\"\nlayout = \"stack\"\n",
        3,
        "unknown variant `stack`",
    );
    bad(
        "[[rules]]\napp_id = \"x\"\nsnap = \"middle\"\n",
        3,
        "unknown variant `middle`",
    );
    bad(
        "[[rules]]\napp_id = \"x\"\nsnap = \"top\"\n",
        3,
        "unknown variant `top`",
    );
    bad("[[rules]]\napp_id = \"x\"\nsnap = true\n", 3, "");
    bad("[[rules]]\napp_id = \"x\"\nalways_on_top = \"yes\"\n", 3, "");
    bad(
        "[[rules]]\napp_id = \"x\"\nall-workspaces = true\n",
        3,
        "unknown field `all-workspaces`",
    );
}

/// Every new action, by its name in the file.
const NEW_ACTIONS: &[(&str, Action)] = &[
    ("next-layout", Action::NextLayout),
    ("previous-layout", Action::PreviousLayout),
    ("swap-left", Action::SwapLeft),
    ("swap-right", Action::SwapRight),
    ("swap-up", Action::SwapUp),
    ("swap-down", Action::SwapDown),
    ("increase-masters", Action::IncreaseMasters),
    ("decrease-masters", Action::DecreaseMasters),
    ("rotate-layout", Action::RotateLayout),
    ("cycle-column-width", Action::CycleColumnWidth),
    ("cycle-column-width-back", Action::CycleColumnWidthBack),
    ("toggle-tabbed-column", Action::ToggleTabbedColumn),
    ("centre-column", Action::CentreColumn),
    ("move-column-to-workspace-up", Action::MoveColumnToWorkspaceUp),
    ("move-column-to-workspace-down", Action::MoveColumnToWorkspaceDown),
    ("move-column-to-output-left", Action::MoveColumnToOutputLeft),
    ("move-column-to-output-right", Action::MoveColumnToOutputRight),
    ("snap-left", Action::SnapLeft),
    ("snap-right", Action::SnapRight),
    ("snap-up", Action::SnapUp),
    ("snap-down", Action::SnapDown),
    ("toggle-always-on-top", Action::ToggleAlwaysOnTop),
    ("toggle-on-all-workspaces", Action::ToggleOnAllWorkspaces),
    ("move-workspace-to-output-left", Action::MoveWorkspaceToOutputLeft),
    ("move-workspace-to-output-right", Action::MoveWorkspaceToOutputRight),
    ("focus-workspace-previous", Action::FocusWorkspacePrevious),
    ("move-to-scratchpad", Action::MoveToScratchpad),
    ("toggle-scratchpad", Action::ToggleScratchpad),
];

#[test]
fn every_new_action_loads_and_round_trips() {
    for (name, action) in NEW_ACTIONS {
        let c = good(&binding(&format!("action = \"{name}\"")));
        assert_eq!(&c.bindings[0].action, action, "{name}");
        let text = toml::to_string(&c).unwrap();
        assert!(text.contains(&format!("action = \"{name}\"")), "{text}");
        assert_eq!(good(&text), c, "{name}");
        // None of them takes an argument.
        bad(
            &binding(&format!("action = \"{name}\"\ncommand = [\"foot\"]")),
            2,
            "only action \"spawn\" takes a command",
        );
        bad(
            &binding(&format!("action = \"{name}\"\nworkspace = 2")),
            2,
            "only action \"focus-workspace\" takes a workspace",
        );
        bad(
            &binding(&format!("action = \"{name}\"\nlayout = \"grid\"")),
            2,
            "only action \"set-layout\" takes a layout",
        );
    }
}

#[test]
fn set_layout_takes_a_layout() {
    for kind in LayoutKind::ALL {
        let c = good(&binding(&format!(
            "action = \"set-layout\"\nlayout = \"{}\"",
            kind.name()
        )));
        assert_eq!(c.bindings[0].action, Action::SetLayout { layout: kind });
    }
    bad(
        &binding("action = \"set-layout\""),
        2,
        "needs layout = \"name\" (one of columns, master-stack",
    );
    bad(
        &binding("action = \"set-layout\"\nlayout = \"tiles\""),
        4,
        "unknown variant `tiles`",
    );
    bad(&binding("action = \"set-layout\"\nlayout = 2"), 4, "");
    bad(
        &binding("action = \"set-layout\"\nlayout = \"grid\"\nworkspace = 1"),
        2,
        "only action \"focus-workspace\" takes a workspace",
    );
}

#[test]
fn focus_workspace_takes_a_number_or_a_name() {
    let fw = |v: &str| binding(&format!("action = \"focus-workspace\"\nworkspace = {v}"));
    assert_eq!(
        good(&fw("3")).bindings[0].action,
        Action::FocusWorkspace { workspace: 3 }
    );
    assert_eq!(
        good(&fw("\"web\"")).bindings[0].action,
        Action::FocusWorkspaceNamed { name: "web".into() }
    );
    assert_eq!(
        good(&fw("\"2fa\"")).bindings[0].action,
        Action::FocusWorkspaceNamed { name: "2fa".into() }
    );
    bad(&fw("0"), 4, "counts from 1");
    bad(&fw("-1"), 4, "counts from 1");
    bad(&fw("\"2\""), 4, "is a number");
    bad(&fw("\"\""), 4, "workspace must not be empty");
    bad(&fw("1.5"), 4, "");
    bad(&fw("true"), 4, "");
    bad(
        &binding("action = \"focus-workspace\""),
        2,
        "needs workspace = N (counting from 1) or workspace = \"name\"",
    );
}

#[test]
fn the_default_bindings_of_the_new_actions() {
    let d = MetatorConfig::default();
    for (key, action) in [
        ("Super+Shift+Space", Action::NextLayout),
        ("Super+Ctrl+Space", Action::PreviousLayout),
        ("Super+Shift+Up", Action::SwapUp),
        ("Super+Shift+Down", Action::SwapDown),
        ("Super+I", Action::IncreaseMasters),
        ("Super+Shift+I", Action::DecreaseMasters),
        ("Super+O", Action::RotateLayout),
        ("Super+R", Action::CycleColumnWidth),
        ("Super+Shift+R", Action::CycleColumnWidthBack),
        ("Super+W", Action::ToggleTabbedColumn),
        ("Super+C", Action::CentreColumn),
        ("Super+Ctrl+Page_Up", Action::MoveColumnToWorkspaceUp),
        ("Super+Ctrl+Page_Down", Action::MoveColumnToWorkspaceDown),
        ("Super+Alt+Left", Action::SnapLeft),
        ("Super+Alt+Right", Action::SnapRight),
        ("Super+Alt+Up", Action::SnapUp),
        ("Super+Alt+Down", Action::SnapDown),
        ("Super+Shift+T", Action::ToggleAlwaysOnTop),
        ("Super+Shift+A", Action::ToggleOnAllWorkspaces),
        ("Super+Alt+Shift+Left", Action::MoveWorkspaceToOutputLeft),
        ("Super+Alt+Shift+Right", Action::MoveWorkspaceToOutputRight),
        ("Super+grave", Action::FocusWorkspacePrevious),
        ("Super+Shift+minus", Action::MoveToScratchpad),
        ("Super+S", Action::ToggleScratchpad),
    ] {
        assert_eq!(d.action_for(&chord(key)), Some(&action), "{key}");
    }
    // The ones with no default chord, and set-layout (it needs an argument).
    let unbound = [
        "swap-left",
        "swap-right",
        "move-column-to-output-left",
        "move-column-to-output-right",
    ];
    for (name, action) in NEW_ACTIONS {
        let bound = d.bindings.iter().any(|b| &b.action == action);
        assert_eq!(bound, !unbound.contains(name), "{name}");
    }
    assert!(!d.bindings.iter().any(|b| matches!(b.action, Action::SetLayout { .. })));
    // The old bindings keep their chords: nothing the new ones wanted was taken.
    assert_eq!(d.action_for(&chord("Super+Space")), Some(&Action::ToggleMode));
    assert_eq!(d.action_for(&chord("Super+Shift+Left")), Some(&Action::MoveColumnLeft));
    assert_eq!(d.action_for(&chord("Super+minus")), Some(&Action::ShrinkColumn));
    assert_eq!(d.action_for(&chord("Super+Ctrl+Left")), Some(&Action::FocusOutputLeft));
    assert_eq!(
        d.action_for(&chord("Super+Shift+Page_Up")),
        Some(&Action::MoveWindowToWorkspaceUp)
    );
    let mut chords: Vec<String> = d.bindings.iter().map(|b| b.chord.to_string()).collect();
    let n = chords.len();
    chords.sort();
    chords.dedup();
    assert_eq!(chords.len(), n, "no default chord is bound twice");
}

#[test]
fn a_duplicate_chord_with_a_new_action_is_reported() {
    bad(
        "[[bindings]]\nchord = \"Super+S\"\naction = \"toggle-scratchpad\"\n\n[[bindings]]\nchord = \"super+s\"\naction = \"snap-left\"\n",
        6,
        "bound more than once",
    );
}

#[test]
fn bad_files_report_the_line() {
    let e = |name: &str, line: usize, text: &str| {
        let err = load_file::<MetatorConfig>(&file(name)).expect_err(name);
        assert_eq!(err.line, Some(line), "{name}: {err}");
        assert!(err.message.contains(text), "{name}: {err}");
        assert!(err.to_string().contains(&format!("{name}:{line}:")), "{err}");
    };
    e("bad-metator-layout-cycle-duplicate.toml", 4, "listed more than once");
    e("bad-metator-layout-ratio.toml", 4, "between 0.1 and 0.9");
    e("bad-metator-presets-order.toml", 4, "ascending");
    e("bad-metator-workspace-duplicate.toml", 10, "used more than once");
    e("bad-metator-set-layout.toml", 4, "needs layout");
    e("bad-metator-rule-snap.toml", 5, "unknown variant `middle`");
}

#[test]
fn struts_keep_room_at_each_side() {
    let c = good("[layout.struts]\nleft = 48\ntop = 32\nbottom = 12\n");
    assert_eq!(
        c.layout.struts,
        StrutsConfig {
            left: 48,
            top: 32,
            right: 0,
            bottom: 12
        }
    );
    assert_eq!(MetatorConfig::default().layout.struts, StrutsConfig::default());
    bad("[layout.struts]\nleft = -1\n", 2, "a strut must be between 0 and 2048");
    bad("[layout.struts]\ntop = 4096\n", 2, "a strut must be between 0 and 2048");
    bad("[layout.struts]\nmiddle = 3\n", 2, "unknown field");
}

#[test]
fn fixed_workspaces_are_counted() {
    assert_eq!(MetatorConfig::default().fixed_workspaces.count, 0);
    let c = good("[fixed_workspaces]\ncount = 10\n\n[[workspaces]]\nname = \"web\"\n");
    assert_eq!(c.fixed_workspaces.count, 10);
    assert_eq!(c.workspaces.len(), 1, "named workspaces sit beside it");
    bad("[fixed_workspaces]\ncount = 100\n", 2, "count must be between 0 and 99");
    bad("[fixed_workspaces]\nnumber = 3\n", 2, "unknown field");
}
