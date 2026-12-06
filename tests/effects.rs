//! `[effects]` and the effect keys of `[[rules]]` in `metator.toml`.

use std::path::Path;

use victi_config::*;

fn load(src: &str) -> Result<MetatorConfig, ConfigError> {
    load_str::<MetatorConfig>(Path::new("metator.toml"), src)
}

fn good(src: &str) -> MetatorConfig {
    load(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

#[track_caller]
fn bad(src: &str, line: usize, text: &str) {
    let e = load(src).expect_err(src);
    assert_eq!(e.line, Some(line), "{src}: {e}");
    assert!(e.message.contains(text), "{src}: {e}");
}

#[test]
fn everything_is_off_by_default() {
    let c = MetatorConfig::default();
    assert_eq!(c.effects, EffectsConfig::default());
    assert!(!c.effects.any());
    assert_eq!(c.effects.inactive_opacity, 1.0);
    assert_eq!(c.effects.blur, 0.0);
    assert_eq!(c.effects.corner_radius, 0.0);
    assert!(!c.effects.shadow);
    assert_eq!(c.effects.inactive_dim, 0.0);
    assert!(!c.effects.fullscreen);
    assert!(c.effects.shader.is_empty());
}

#[test]
fn the_shipped_defaults_are_the_built_in_ones() {
    let shipped = good(include_str!("../defaults/metator.toml"));
    assert_eq!(shipped.effects, EffectsConfig::default());
}

#[test]
fn the_effects_table_is_read() {
    let c = good(
        "[effects]\ninactive_opacity = 0.9\nblur = 12\nblur_tint = 0.2\nblur_tint_color = \"#102030\"\n\
         corner_radius = 10\nshadow = true\nshadow_radius = 30\nshadow_offset = [2, 8]\n\
         shadow_color = \"#000010\"\nshadow_opacity = 0.5\nshadow_active = 1.5\ninactive_dim = 0.25\n\
         dim_color = \"#000000\"\nfullscreen = true\nshader = \"/tmp/x.wgsl\"\nshader_animated = true\n",
    );
    let e = &c.effects;
    assert!(e.any());
    assert_eq!(e.inactive_opacity, 0.9);
    assert_eq!(e.blur, 12.0);
    assert_eq!(e.blur_tint_color, Some(Color::rgb(0x10, 0x20, 0x30)));
    assert_eq!(e.corner_radius, 10.0);
    assert!(e.shadow);
    assert_eq!(e.shadow_offset, [2, 8]);
    assert_eq!(e.shadow_active, 1.5);
    assert_eq!(e.inactive_dim, 0.25);
    assert!(e.fullscreen && e.shader_animated);
    assert_eq!(e.shader, "/tmp/x.wgsl");
}

#[test]
fn out_of_range_values_are_refused_with_their_line() {
    bad(
        "[effects]\ninactive_opacity = 0\n",
        2,
        "inactive_opacity must be between 0.1 and 1",
    );
    bad("[effects]\nblur = 65\n", 2, "blur must be between 0 and 64");
    bad("[effects]\ncorner_radius = -1\n", 2, "corner_radius");
    bad("[effects]\nshadow_radius = 200\n", 2, "shadow_radius");
    bad("[effects]\nshadow_active = 3\n", 2, "shadow_active");
    bad("[effects]\ninactive_dim = 1.5\n", 2, "inactive_dim");
    bad("[effects]\nshadow_color = \"red\"\n", 2, "#rrggbb");
    bad("[effects]\nglow = true\n", 2, "glow");
}

#[test]
fn rules_take_effect_keys() {
    let c = good(
        "[[rules]]\napp_id = \"kitty\"\ninactive_opacity = 0.8\nblur = 16\ncorner = 12\nshadow = false\n\
         dim = 0.3\ntint = { color = \"#ff8800\", amount = 0.1, saturation = 1.2 }\n\
         shader = \"~/look.wgsl\"\nshader_animated = true\noverride_redirect = true\n",
    );
    let r = &c.rules[0];
    assert_eq!(r.inactive_opacity, Some(0.8));
    assert_eq!(r.blur, Some(16.0));
    assert_eq!(r.corner, Some(12.0));
    assert_eq!(r.shadow, Some(false));
    assert_eq!(r.dim, Some(0.3));
    let tint = r.tint.unwrap();
    assert_eq!(tint.color, Some(Color::rgb(0xff, 0x88, 0)));
    assert_eq!((tint.amount, tint.saturation, tint.brightness), (0.1, 1.2, 1.0));
    assert_eq!(r.shader.as_deref(), Some("~/look.wgsl"));
    assert_eq!(r.shader_animated, Some(true));
    assert_eq!(r.override_redirect, Some(true));
    // Unset keys stay unset (the window keeps what [effects] says).
    let plain = good("[[rules]]\napp_id = \"x\"\nfloating = true\n");
    assert_eq!(plain.rules[0].blur, None);
    assert_eq!(plain.rules[0].tint, None);
}

#[test]
fn bad_rule_effects_are_refused() {
    bad(
        "[[rules]]\napp_id = \"x\"\ncorner = 100\n",
        3,
        "corner must be between 0 and 64",
    );
    bad("[[rules]]\napp_id = \"x\"\ndim = 2\n", 3, "dim");
    bad("[[rules]]\napp_id = \"x\"\nblur = -3\n", 3, "blur");
    bad("[[rules]]\napp_id = \"x\"\ntint = { amount = 2 }\n", 3, "tint.amount");
    bad("[[rules]]\napp_id = \"x\"\ntint = { hue = 2 }\n", 3, "hue");
}

#[test]
fn effects_round_trip_through_toml() {
    let mut c = MetatorConfig::default();
    c.effects.blur = 8.0;
    c.effects.shadow = true;
    c.effects.dim_color = Some(Color::rgb(1, 2, 3));
    let text = toml::to_string(&c).unwrap();
    let back = good(&text);
    assert_eq!(back.effects, c.effects);
}
