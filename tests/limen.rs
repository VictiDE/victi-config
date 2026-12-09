use std::path::{Path, PathBuf};

use victi_config::*;

fn file(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/files").join(name)
}

fn load(src: &str) -> Result<LimenConfig, ConfigError> {
    load_str::<LimenConfig>(Path::new("limen.toml"), src)
}

/// `src` must be rejected at `line` with a message containing `text`.
fn bad(src: &str, line: usize, text: &str) {
    let e = load(src).expect_err(src);
    assert_eq!(e.line, Some(line), "{src}: {e}");
    assert!(e.message.contains(text), "{src}: {e}");
    assert!(e.to_string().starts_with(&format!("limen.toml:{line}:")), "{e}");
}

fn good(src: &str) -> LimenConfig {
    load(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

#[test]
fn defaults_file_equals_defaults_in_code() {
    let c: LimenConfig = load_str(Path::new("limen.toml"), LimenConfig::DEFAULTS_TOML).unwrap();
    assert_eq!(c, LimenConfig::default());
}

#[test]
fn defaults() {
    let c = LimenConfig::default();
    assert_eq!(c.version, 1);
    assert_eq!(c.input.keyboard.layout, "us");
    assert_eq!(c.input.keyboard.repeat_delay, 600);
    assert_eq!(c.input.keyboard.repeat_rate, 25);
    assert!(!c.input.keyboard.numlock);
    assert_eq!(c.input.pointer.accel_profile, AccelProfile::Adaptive);
    assert_eq!(c.input.pointer.scroll_factor, 1.0);
    assert!(c.input.touchpad.tap && c.input.touchpad.natural_scroll);
    assert_eq!(c.input.touchpad.click_method, ClickMethod::ButtonAreas);
    assert_eq!(c.input.touchpad.scroll_method, ScrollMethod::TwoFinger);
    assert!(c.outputs.is_empty());
    assert_eq!(c.cursor.size, 24);
    assert!(c.motion.enabled);
    assert_eq!(c.motion.spring_stiffness, 800.0);
    assert_eq!(c.motion.damping_ratio, 1.0);
    assert_eq!(
        c.render,
        RenderConfig {
            gpu: None,
            max_blur_radius: None
        }
    );
    assert!(c.xwayland.enabled);
    assert_eq!(c.xwayland.command, "xwayland-satellite");
    let o = OutputConfig::default();
    assert!(o.enabled && o.mode.is_none() && o.position.is_none());
    assert_eq!((o.scale, o.transform, o.vrr), (1.0, Transform::Normal, Vrr::Off));
}

#[test]
fn missing_and_empty_file_are_defaults() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(load_dir::<LimenConfig>(d.path()).unwrap(), LimenConfig::default());
    assert_eq!(good(""), LimenConfig::default());
}

#[test]
fn good_file_layers_over_defaults() {
    let c = load_file::<LimenConfig>(&file("good-limen.toml")).unwrap();
    let k = &c.input.keyboard;
    assert_eq!((k.layout.as_str(), k.variant.as_str()), ("us,de", "intl,"));
    assert_eq!(k.options, "ctrl:nocaps,compose:ralt");
    assert_eq!((k.repeat_delay, k.repeat_rate, k.numlock), (300, 40, true));
    assert_eq!(k.model, "", "unset key keeps its default");
    let p = &c.input.pointer;
    assert_eq!(
        (p.accel_speed, p.accel_profile, p.left_handed, p.scroll_factor),
        (-0.25, AccelProfile::Flat, true, 2.0)
    );
    let t = &c.input.touchpad;
    assert!(!t.natural_scroll && !t.tap_drag && t.tap && t.disable_while_typing);
    assert_eq!(
        (t.click_method, t.scroll_method),
        (ClickMethod::Clickfinger, ScrollMethod::Edge)
    );
    assert_eq!(c.outputs.len(), 2);
    let a = &c.outputs[0];
    assert_eq!(a.name.as_deref(), Some("DP-1"));
    assert_eq!(
        a.mode,
        Some(OutputMode {
            width: 2560,
            height: 1440,
            refresh: Some(144.0)
        })
    );
    assert_eq!((a.scale, a.vrr, a.enabled), (1.25, Vrr::Fullscreen, true));
    assert_eq!(a.position, Some(Position { x: 0, y: 0 }));
    let b = &c.outputs[1];
    assert_eq!(b.name, None);
    assert_eq!(
        b.mode,
        Some(OutputMode {
            width: 3840,
            height: 2160,
            refresh: None
        })
    );
    assert_eq!((b.transform, b.enabled), (Transform::Flipped90, false));
    assert_eq!(b.position, Some(Position { x: 2560, y: -200 }));
    assert_eq!((c.cursor.theme.as_str(), c.cursor.size), ("Adwaita", 32));
    assert_eq!(
        (c.motion.spring_stiffness, c.motion.damping_ratio, c.motion.enabled),
        (1200.0, 0.8, true)
    );
    assert!(c.render.software());
    assert_eq!(c.render.max_blur_radius, Some(24));
    assert!(!c.xwayland.enabled);
    assert_eq!(c.xwayland.command, "Xwayland");
}

#[test]
fn bad_files_report_the_line() {
    let e = load_file::<LimenConfig>(&file("bad-limen-typo-key.toml")).unwrap_err();
    assert_eq!(e.line, Some(4));
    assert!(e.message.contains("unknown field `layuot`"), "{e}");
    assert!(e.to_string().contains("bad-limen-typo-key.toml:4:"), "{e}");
    let e = load_file::<LimenConfig>(&file("bad-limen-scale.toml")).unwrap_err();
    assert_eq!(e.line, Some(5));
    assert!(e.message.contains("scale must be between 0.5 and 4, found 9"), "{e}");
    let e = load_file::<LimenConfig>(&file("bad-limen-mode.toml")).unwrap_err();
    assert_eq!(e.line, Some(5));
    assert!(e.message.contains("2560x1440@144"), "{e}");
    let e = load_file::<LimenConfig>(&file("bad-limen-output-no-selector.toml")).unwrap_err();
    assert_eq!(e.line, Some(7));
    assert!(
        e.message.contains("needs at least one of name, make, model or serial"),
        "{e}"
    );
}

#[test]
fn unknown_keys_are_errors_in_every_table() {
    bad("bogus = 1", 1, "unknown field `bogus`");
    bad("[input]\nmouse = 1", 2, "unknown field `mouse`");
    bad("[input.pointer]\ntap = true", 2, "unknown field `tap`");
    bad("[input.touchpad]\nspeed = 1", 2, "unknown field `speed`");
    bad("[[output]]\nname = \"a\"\nrefresh = 60", 3, "unknown field `refresh`");
    bad(
        "[[output]]\nname = \"a\"\nposition = { x = 1, z = 2 }",
        3,
        "unknown field `z`",
    );
    bad("[cursor]\nthemes = \"x\"", 2, "unknown field `themes`");
    bad("[motion]\nspeed = 1", 2, "unknown field `speed`");
    bad("[render]\ncpu = \"x\"", 2, "unknown field `cpu`");
    bad("[xwayland]\ncmd = \"x\"", 2, "unknown field `cmd`");
}

#[test]
fn keyboard_rules() {
    good("[input.keyboard]\nrepeat_delay = 100\nrepeat_rate = 1");
    good("[input.keyboard]\nrepeat_delay = 5000\nrepeat_rate = 200");
    bad(
        "[input.keyboard]\nrepeat_delay = 99",
        2,
        "repeat_delay must be between 100 and 5000, found 99",
    );
    bad(
        "[input.keyboard]\nrepeat_delay = 5001",
        2,
        "repeat_delay must be between 100 and 5000",
    );
    bad("[input.keyboard]\nrepeat_delay = -5", 2, "found -5");
    bad(
        "[input.keyboard]\nrepeat_rate = 0",
        2,
        "repeat_rate must be between 1 and 200, found 0",
    );
    bad(
        "[input.keyboard]\nrepeat_rate = 201",
        2,
        "repeat_rate must be between 1 and 200",
    );
    bad("[input.keyboard]\nrepeat_rate = 2.5", 2, "invalid type");
    bad("[input.keyboard]\nlayout = \"\"", 2, "layout must not be empty");
    bad("[input.keyboard]\nlayout = \"us de\"", 2, "layout must not contain");
    bad("[input.keyboard]\nvariant = \"a b\"", 2, "variant must not contain");
    bad("[input.keyboard]\noptions = \"a, b\"", 2, "options must not contain");
    bad("[input.keyboard]\nmodel = \"pc 105\"", 2, "model must not contain");
    bad("[input.keyboard]\nnumlock = \"yes\"", 2, "invalid type");
    assert_eq!(good("[input.keyboard]\nvariant = \"\"").input.keyboard.variant, "");
}

#[test]
fn pointer_and_touchpad_rules() {
    for table in ["pointer", "touchpad"] {
        let t = |body: &str| format!("[input.{table}]\n{body}");
        good(&t("accel_speed = 1"));
        good(&t("accel_speed = -1.0"));
        bad(
            &t("accel_speed = 1.01"),
            2,
            "accel_speed must be between -1 and 1, found 1.01",
        );
        bad(&t("accel_speed = -1.5"), 2, "accel_speed must be between -1 and 1");
        bad(&t("accel_speed = \"fast\""), 2, "invalid type");
        good(&t("accel_profile = \"flat\""));
        bad(&t("accel_profile = \"linear\""), 2, "unknown variant `linear`");
        good(&t("scroll_factor = 0.1"));
        good(&t("scroll_factor = 10"));
        bad(
            &t("scroll_factor = 0.05"),
            2,
            "scroll_factor must be between 0.1 and 10",
        );
        bad(
            &t("scroll_factor = 11"),
            2,
            "scroll_factor must be between 0.1 and 10, found 11",
        );
        bad(&t("natural_scroll = 1"), 2, "invalid type");
        bad(&t("left_handed = \"no\""), 2, "invalid type");
    }
    good("[input.touchpad]\ntap = false\ntap_drag = false\ndisable_while_typing = false");
    bad("[input.touchpad]\ntap = 2", 2, "invalid type");
    assert_eq!(
        good("[input.touchpad]\nclick_method = \"clickfinger\"")
            .input
            .touchpad
            .click_method,
        ClickMethod::Clickfinger
    );
    bad(
        "[input.touchpad]\nclick_method = \"button-areas\"",
        2,
        "unknown variant `button-areas`",
    );
    bad(
        "[input.touchpad]\nclick_method = \"areas\"",
        2,
        "unknown variant `areas`",
    );
    assert_eq!(
        good("[input.touchpad]\nscroll_method = \"edge\"")
            .input
            .touchpad
            .scroll_method,
        ScrollMethod::Edge
    );
    bad(
        "[input.touchpad]\nscroll_method = \"two-finger\"",
        2,
        "unknown variant `two-finger`",
    );
    bad(
        "[input.touchpad]\nscroll_method = \"on_button_down\"",
        2,
        "unknown variant",
    );
}

#[test]
fn output_mode_parsing() {
    let m = |s: &str| s.parse::<OutputMode>();
    assert_eq!(
        m("2560x1440@144").unwrap(),
        OutputMode {
            width: 2560,
            height: 1440,
            refresh: Some(144.0)
        }
    );
    assert_eq!(
        m("1920x1080").unwrap(),
        OutputMode {
            width: 1920,
            height: 1080,
            refresh: None
        }
    );
    assert_eq!(m("1920x1080@59.94").unwrap().refresh, Some(59.94));
    for s in ["2560x1440@144", "1920x1080", "1920x1080@59.94", "800x600@60"] {
        assert_eq!(m(s).unwrap().to_string(), s, "display round trip");
    }
    for s in [
        "",
        "2560",
        "2560x",
        "x1440",
        "2560X1440",
        "2560x1440@",
        "2560x1440@fast",
        "2560x1440@-60",
        "2560x1440@1.2.3",
        "2560 x 1440",
        "+2560x1440",
        "2560x1440@144Hz",
        "2560x1440@@60",
    ] {
        assert!(m(s).unwrap_err().contains("2560x1440@144"), "{s:?}");
    }
    assert!(m("0x1080").unwrap_err().contains("width must be between 1 and 65535"));
    assert!(
        m("1920x70000")
            .unwrap_err()
            .contains("height must be between 1 and 65535")
    );
    assert!(m("1920x1080@0").unwrap_err().contains("refresh rate must be above 0"));
    assert!(m("1920x1080@1001").unwrap_err().contains("at most 1000"));
}

#[test]
fn output_rules() {
    let o = |body: &str| format!("[[output]]\nname = \"DP-1\"\n{body}");
    good(&o("scale = 0.5"));
    good(&o("scale = 4"));
    bad(&o("scale = 0.49"), 3, "scale must be between 0.5 and 4, found 0.49");
    bad(&o("scale = 4.5"), 3, "scale must be between 0.5 and 4");
    bad(&o("scale = 0"), 3, "scale must be between 0.5 and 4");
    bad(&o("scale = \"2\""), 3, "invalid type");
    bad(&o("mode = \"2560x1440@\""), 3, "expected a mode like");
    bad(&o("mode = 1440"), 3, "invalid type");
    bad(&o("mode = \"0x0\""), 3, "mode width must be between 1 and 65535");
    bad(&o("position = { x = \"a\" }"), 3, "invalid type");
    assert_eq!(
        good(&o("position = { x = 10 }")).outputs[0].position,
        Some(Position { x: 10, y: 0 })
    );
    good(&o("enabled = false"));
    bad(&o("enabled = \"off\""), 3, "invalid type");

    // Every transform.
    for (s, t) in [
        ("normal", Transform::Normal),
        ("90", Transform::Rotate90),
        ("180", Transform::Rotate180),
        ("270", Transform::Rotate270),
        ("flipped", Transform::Flipped),
        ("flipped-90", Transform::Flipped90),
        ("flipped-180", Transform::Flipped180),
        ("flipped-270", Transform::Flipped270),
    ] {
        assert_eq!(good(&o(&format!("transform = \"{s}\""))).outputs[0].transform, t, "{s}");
    }
    bad(
        &o("transform = \"45\""),
        3,
        "unknown transform \"45\" (expected one of: normal, 90",
    );
    bad(&o("transform = \"flipped-45\""), 3, "unknown transform");
    bad(&o("transform = 90"), 3, "transform = \"90\"");

    for (s, v) in [("off", Vrr::Off), ("on", Vrr::On), ("fullscreen", Vrr::Fullscreen)] {
        assert_eq!(good(&o(&format!("vrr = \"{s}\""))).outputs[0].vrr, v, "{s}");
    }
    bad(&o("vrr = \"auto\""), 3, "unknown variant `auto`");
    bad(&o("vrr = true"), 3, "wanted string");
}

#[test]
fn output_selection() {
    bad(
        "[[output]]\nscale = 1",
        1,
        "needs at least one of name, make, model or serial",
    );
    bad("[[output]]\nname = \"\"", 2, "name must not be empty");
    bad("[[output]]\nmake = \" \"", 2, "make must not be empty");
    bad("[[output]]\nmodel = \"\"", 2, "model must not be empty");
    bad("[[output]]\nserial = \"\"", 2, "serial must not be empty");
    bad(
        "[[output]]\nname = \"DP-1\"\n\n[[output]]\nname = \"DP-1\"",
        4,
        "selects the same outputs as an earlier one",
    );
    // Same name but different serial is not the same selector.
    good("[[output]]\nname = \"DP-1\"\n\n[[output]]\nname = \"DP-1\"\nserial = \"1\"");

    let c = good(
        "[[output]]\nname = \"DP-1\"\nscale = 2\n\n[[output]]\nmake = \"Dell\"\nmodel = \"U\"\nscale = 1.5\n\n[[output]]\nmake = \"Dell\"\nscale = 1.25\n",
    );
    let scale = |n, ma, mo, se| c.output_for(n, ma, mo, se).map(|o| o.scale);
    assert_eq!(scale("DP-1", "Dell", "U", "9"), Some(2.0), "first match wins");
    assert_eq!(
        scale("HDMI-A-1", "Dell", "U", "9"),
        Some(1.5),
        "make and model both must match"
    );
    assert_eq!(scale("HDMI-A-1", "Dell", "X", "9"), Some(1.25));
    assert_eq!(scale("HDMI-A-1", "LG", "U", "9"), None);
    assert_eq!(scale("HDMI-A-1", "", "", ""), None);
}

#[test]
fn cursor_rules() {
    good("[cursor]\nsize = 8");
    good("[cursor]\nsize = 256");
    bad("[cursor]\nsize = 7", 2, "size must be between 8 and 256, found 7");
    bad("[cursor]\nsize = 257", 2, "size must be between 8 and 256");
    bad("[cursor]\nsize = 24.5", 2, "invalid type");
    bad("[cursor]\ntheme = \"\"", 2, "theme must not be empty");
    bad("[cursor]\ntheme = 3", 2, "invalid type");
}

#[test]
fn motion_rules_and_reduced_motion_override() {
    good("[motion]\nspring_stiffness = 10\ndamping_ratio = 0.1");
    good("[motion]\nspring_stiffness = 10000\ndamping_ratio = 5");
    bad(
        "[motion]\nspring_stiffness = 9",
        2,
        "spring_stiffness must be between 10 and 10000, found 9",
    );
    bad(
        "[motion]\nspring_stiffness = 10001",
        2,
        "spring_stiffness must be between 10 and 10000",
    );
    bad(
        "[motion]\ndamping_ratio = 0.05",
        2,
        "damping_ratio must be between 0.1 and 5, found 0.05",
    );
    bad(
        "[motion]\ndamping_ratio = 5.1",
        2,
        "damping_ratio must be between 0.1 and 5",
    );
    bad("[motion]\nenabled = 1", 2, "invalid type");

    let mut shared = Appearance::default();
    let m = good("[motion]\nspring_stiffness = 500");
    assert_eq!(
        m.motion.resolve(&shared),
        m.motion,
        "no override while reduced_motion is off"
    );
    shared.reduced_motion = true;
    let r = m.motion.resolve(&shared);
    assert!(!r.enabled, "reduced_motion switches motion off");
    assert_eq!(r.spring_stiffness, 500.0, "the other values are kept");
    let off = good("[motion]\nenabled = false").motion;
    shared.reduced_motion = false;
    assert!(!off.resolve(&shared).enabled, "reduced_motion never switches motion on");
}

#[test]
fn the_workspace_transition_is_a_kind_turned_off_with_motion() {
    use victi_config::WorkspaceMotion;
    assert_eq!(good("").motion.workspace, WorkspaceMotion::Slide, "slide by default");
    for (text, kind) in [
        ("slide", WorkspaceMotion::Slide),
        ("fade", WorkspaceMotion::Fade),
        ("none", WorkspaceMotion::None),
    ] {
        let m = good(&format!("[motion]\nworkspace = \"{text}\"")).motion;
        assert_eq!(m.workspace, kind);
        assert_eq!(kind.name(), text);
    }
    bad("[motion]\nworkspace = \"zoom\"", 2, "unknown variant `zoom`");
    let mut shared = Appearance::default();
    let m = good("[motion]\nworkspace = \"fade\"").motion;
    assert_eq!(m.workspace.resolve(&m, &shared), WorkspaceMotion::Fade);
    shared.reduced_motion = true;
    assert_eq!(
        m.workspace.resolve(&m, &shared),
        WorkspaceMotion::None,
        "reduced motion: at once"
    );
    shared.reduced_motion = false;
    let off = good("[motion]\nenabled = false\nworkspace = \"slide\"").motion;
    assert_eq!(
        off.workspace.resolve(&off, &shared),
        WorkspaceMotion::None,
        "motion off: at once"
    );
}

#[test]
fn render_and_xwayland_rules() {
    assert_eq!(good("[render]\ngpu = \"nvidia\"").render.gpu.as_deref(), Some("nvidia"));
    assert!(!good("[render]\ngpu = \"nvidia\"").render.software());
    assert!(good("[render]\ngpu = \"software\"").render.software());
    bad("[render]\ngpu = \"\"", 2, "gpu must not be empty");
    good("[render]\nmax_blur_radius = 1");
    good("[render]\nmax_blur_radius = 256");
    bad(
        "[render]\nmax_blur_radius = 0",
        2,
        "max_blur_radius must be between 1 and 256, found 0",
    );
    bad(
        "[render]\nmax_blur_radius = 300",
        2,
        "max_blur_radius must be between 1 and 256",
    );
    bad("[render]\nmax_blur_radius = \"big\"", 2, "invalid type");
    bad("[xwayland]\ncommand = \"\"", 2, "command must not be empty");
    bad("[xwayland]\nenabled = \"yes\"", 2, "invalid type");
    assert_eq!(
        good("[xwayland]\nenabled = false").xwayland.command,
        "xwayland-satellite"
    );
}

#[test]
fn version_rules() {
    bad("version = 2", 1, "update VictiDE");
    bad("version = 0", 1, "no migration from version 0");
}

#[test]
fn serialised_values_round_trip() {
    let d = LimenConfig::default();
    let text = toml::to_string(&d).unwrap();
    assert_eq!(good(&text), d);
    let c = load_file::<LimenConfig>(&file("good-limen.toml")).unwrap();
    let text = toml::to_string(&c).unwrap();
    assert_eq!(good(&text), c, "{text}");
}

#[test]
fn the_primary_output() {
    assert!(!LimenConfig::default().outputs.iter().any(|o| o.primary));
    assert!(LimenConfig::default().primary_output().is_none());
    let c = good("[[output]]\nname = \"DP-1\"\n\n[[output]]\nname = \"HDMI-A-1\"\nprimary = true\n");
    assert!(!c.outputs[0].primary && c.outputs[1].primary, "false unless set");
    assert_eq!(c.primary_output().unwrap().name.as_deref(), Some("HDMI-A-1"));
    good("[[output]]\nname = \"DP-1\"\nprimary = false\n\n[[output]]\nname = \"B\"\nprimary = false\n");
    bad(
        "[[output]]\nname = \"DP-1\"\nprimary = true\n\n[[output]]\nname = \"HDMI-A-1\"\nprimary = true\n",
        5,
        "only one [[output]] can be primary, and the one at line 1 is already",
    );
    bad("[[output]]\nname = \"DP-1\"\nprimary = \"yes\"\n", 3, "invalid type");
    // Disabled or not, the entry says it: one is one.
    bad(
        "[[output]]\nname = \"A\"\nprimary = true\n\n[[output]]\nname = \"B\"\nenabled = false\nprimary = true\n",
        5,
        "only one [[output]] can be primary",
    );
    let text = toml::to_string(&c).unwrap();
    assert_eq!(good(&text), c, "{text}");
}

#[test]
fn the_defaults_file_describes_primary() {
    let t = LimenConfig::DEFAULTS_TOML;
    assert!(t.contains("primary = false") && t.contains("the main monitor"));
}

#[test]
fn animation_shaders() {
    let c = LimenConfig::default();
    assert_eq!(c.motion.shaders, ShadersConfig::default());
    assert_eq!(c.motion.shaders.open, None);
    assert_eq!(
        (c.motion.shaders.open_duration, c.motion.shaders.close_duration),
        (250, 200)
    );
    assert_eq!(c.motion.shaders.open_curve, Curve::EaseOut);

    let m = good(concat!(
        "[motion.shaders]\nopen = \"open.wgsl\"\nclose = '''\n",
        "fn close_color(c: vec2<f32>, a: WindowAnim) -> vec4<f32> { return vec4<f32>(0.0); }\n'''\n",
        "open_duration = 50\nclose_duration = 5000\nopen_curve = \"spring\"\nclose_curve = [0.3, -0.5, 0.7, 1.6]",
    ))
    .motion
    .shaders;
    assert_eq!(m.open.as_deref(), Some("open.wgsl"));
    assert!(m.close.as_deref().unwrap().contains("fn close_color"));
    assert_eq!(m.resize, None);
    assert_eq!((m.open_duration, m.close_duration), (50, 5000));
    assert_eq!(m.open_curve, Curve::Spring);
    assert_eq!(m.close_curve, Curve::Bezier([0.3, -0.5, 0.7, 1.6]));
    assert_eq!(m.open_curve.bezier(), None);
    assert_eq!(Curve::EaseOut.bezier(), Some([0.0, 0.0, 0.58, 1.0]));
    for name in ["linear", "ease", "ease-in", "ease-out", "ease-in-out"] {
        let c = good(&format!("[motion.shaders]\nopen_curve = \"{name}\""))
            .motion
            .shaders
            .open_curve;
        assert!(c.bezier().is_some(), "{name}");
    }

    bad(
        "[motion.shaders]\nopen = \"\"",
        2,
        "a shader is a file name or WGSL source",
    );
    bad("[motion.shaders]\nopen = 3", 2, "invalid type");
    bad(
        "[motion.shaders]\nopen_duration = 49",
        2,
        "between 50 and 5000, found 49",
    );
    bad("[motion.shaders]\nclose_duration = 5001", 2, "between 50 and 5000");
    bad(
        "[motion.shaders]\nopen_curve = \"bouncy\"",
        2,
        "unknown curve \"bouncy\"",
    );
    bad("[motion.shaders]\nopen_curve = [0.1, 0.2, 0.3]", 2, "four numbers");
    bad(
        "[motion.shaders]\nopen_curve = [1.5, 0, 0.5, 1]",
        2,
        "x1 and x2 must be between 0 and 1",
    );
    bad(
        "[motion.shaders]\nopen_curve = [0.5, 0, 0.5, 4]",
        2,
        "y1 and y2 must be between -2 and 3",
    );
    bad("[motion.shaders]\nwobble = 1", 2, "unknown field `wobble`");
    let huge = format!(
        "[motion.shaders]\nopen = \"{{{}\"",
        "x".repeat(ShadersConfig::MAX_SOURCE)
    );
    bad(&huge, 2, "at most 65536 bytes");

    // What a value names.
    let dir = Path::new("/home/u/.config/victi");
    assert_eq!(
        ShadersConfig::source("shaders/open.wgsl", dir),
        ShaderSource::File(dir.join("shaders/open.wgsl"))
    );
    assert_eq!(
        ShadersConfig::source("/opt/s.wgsl", dir),
        ShaderSource::File("/opt/s.wgsl".into())
    );
    assert!(matches!(
        ShadersConfig::source("fn a() {}", dir),
        ShaderSource::Inline(_)
    ));
    assert!(matches!(
        ShadersConfig::source("// a\n// b", dir),
        ShaderSource::Inline(_)
    ));

    // Off with motion: `resolve` keeps the shaders and turns `enabled` off.
    let shared = Appearance {
        reduced_motion: true,
        ..Default::default()
    };
    let r = good("[motion.shaders]\nopen = \"o.wgsl\"").motion.resolve(&shared);
    assert!(!r.enabled);
    assert_eq!(r.shaders.open.as_deref(), Some("o.wgsl"));

    // A curve written back reads the same.
    for curve in [Curve::EaseInOut, Curve::Spring, Curve::Bezier([0.2, -1.0, 0.4, 2.5])] {
        let mut config = LimenConfig::default();
        config.motion.shaders.close_curve = curve;
        let text = toml::to_string(&config).unwrap();
        assert_eq!(good(&text).motion.shaders.close_curve, curve, "{text}");
    }
}
