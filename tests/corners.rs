//! `[hot_corners]` in `metator.toml`: corners of the monitors that run an
//! action when the pointer rests there, with the bindings' actions.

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

#[test]
fn no_corner_by_default() {
    let c = MetatorConfig::default().hot_corners;
    assert!(c.enabled);
    assert!(c.corners.is_empty());
    assert_eq!(c.size, 3);
    assert_eq!(c.delay, 200);
    // The commented default file configures none either.
    let shipped = include_str!("../defaults/metator.toml");
    assert_eq!(good(shipped).hot_corners, c);
}

#[test]
fn a_corner_takes_any_binding_action() {
    let c = good(
        r#"
[hot_corners]
size = 2
delay = 150

[[hot_corners.corner]]
corner = "top-left"
action = "toggle-overview"

[[hot_corners.corner]]
corner = "bottom-right"
on_output = "DP-1"
action = "spawn"
command = ["victi-shell", "msg", "launcher", "toggle"]
delay = 400
in_fullscreen = true

[[hot_corners.corner]]
corner = "top-right"
on_output = "HDMI-A-1"
action = "focus-workspace"
workspace = 2
inner = true
"#,
    )
    .hot_corners;
    assert_eq!(c.size, 2);
    assert_eq!(c.delay, 150);
    assert_eq!(c.corners.len(), 3);
    assert_eq!(c.corners[0], HotCorner::new(Corner::TopLeft, Action::ToggleOverview));
    assert_eq!(c.delay_of(&c.corners[0]), 150);
    let launcher = &c.corners[1];
    assert_eq!(launcher.corner, Corner::BottomRight);
    assert_eq!(launcher.on_output.as_deref(), Some("DP-1"));
    assert_eq!(
        launcher.action,
        Action::Spawn {
            command: vec!["victi-shell".into(), "msg".into(), "launcher".into(), "toggle".into()]
        }
    );
    assert_eq!(c.delay_of(launcher), 400);
    assert!(launcher.in_fullscreen && !launcher.inner);
    assert_eq!(c.corners[2].action, Action::FocusWorkspace { workspace: 2 });
    assert!(c.corners[2].inner);
}

#[test]
fn written_back_it_reads_the_same_and_leaves_the_defaults_out() {
    let mut config = MetatorConfig::default();
    config.hot_corners.corners = vec![
        HotCorner::new(Corner::TopLeft, Action::ToggleOverview),
        HotCorner {
            on_output: Some("DP-1".into()),
            delay: Some(0),
            in_fullscreen: true,
            inner: true,
            ..HotCorner::new(
                Corner::BottomLeft,
                Action::SetColumnWidth {
                    width: "50%".parse().unwrap(),
                },
            )
        },
    ];
    let text = toml::to_string(&config).unwrap();
    assert!(text.contains("[[hot_corners.corner]]"), "{text}");
    let first = &text[text.find("[[hot_corners.corner]]").unwrap()..];
    let first = &first[..first[1..].find("[[").map_or(first.len(), |i| i + 1)];
    assert!(!first.contains("delay") && !first.contains("inner"), "{first}");
    assert_eq!(good(&text), config);
}

#[test]
fn mistakes_are_said_with_their_line() {
    bad(
        "[[hot_corners.corner]]\ncorner = \"middle\"\naction = \"toggle-overview\"\n",
        2,
        "unknown variant",
    );
    bad(
        "[[hot_corners.corner]]\ncorner = \"top-left\"\naction = \"spawn\"\n",
        2,
        "corner \"top-left\": action \"spawn\" needs a non-empty command",
    );
    bad(
        "[[hot_corners.corner]]\ncorner = \"top-left\"\naction = \"toggle-overview\"\ncommand = [\"foot\"]\n",
        2,
        "corner \"top-left\": only action \"spawn\" takes a command",
    );
    bad("[hot_corners]\nsize = 0\n", 2, "size must be between 1 and 64");
    bad("[hot_corners]\ndelay = 9000\n", 2, "delay must be between 0 and 5000");
    bad(
        "[[hot_corners.corner]]\ncorner = \"top-left\"\naction = \"toggle-overview\"\ndelay = -1\n",
        2,
        "delay must be between 0 and 5000",
    );
    let e = load("[[hot_corners.corner]]\ncorner = \"top-left\"\naction = \"toggle-overview\"\nwhat = 1\n")
        .expect_err("an unknown key");
    assert!(e.message.contains("unknown field"), "{e}");
    bad(
        "[[hot_corners.corner]]\ncorner = \"top-left\"\naction = \"toggle-overview\"\n\n\
         [[hot_corners.corner]]\ncorner = \"top-left\"\naction = \"toggle-mode\"\n",
        5,
        "the top-left corner has more than one",
    );
    // The same corner of two outputs, or of one output and of all: fine.
    good(
        "[[hot_corners.corner]]\ncorner = \"top-left\"\naction = \"toggle-overview\"\non_output = \"DP-1\"\n\n\
         [[hot_corners.corner]]\ncorner = \"top-left\"\naction = \"toggle-mode\"\n",
    );
}
