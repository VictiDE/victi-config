//! `[widgets]` of shell.toml: the desktop widgets, their places and options,
//! and the weather that asks nothing until it is turned on.

use std::path::Path;

use victi_config::*;

fn load(src: &str) -> Result<ShellConfig, ConfigError> {
    load_str::<ShellConfig>(Path::new("shell.toml"), src)
}

fn good(src: &str) -> ShellConfig {
    load(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

/// `src` must be rejected at `line` with a message containing `text`.
fn bad(src: &str, line: usize, text: &str) {
    let e = load(src).expect_err(src);
    assert_eq!(e.line, Some(line), "{src}: {e}");
    assert!(e.message.contains(text), "{src}: {e}");
}

#[test]
fn by_default_on_with_no_widgets_and_no_weather() {
    let w = ShellConfig::default().widgets;
    assert!(w.enabled);
    assert_eq!(w.grid, 8);
    assert!(w.items.is_empty());
    assert!(!w.weather.enabled && w.weather.location.is_empty());
    assert!(!w.weather.allowed());
    assert_eq!(w.weather.units, WeatherUnits::Metric);
    // The file victi-config ships says the same.
    assert_eq!(good(ShellConfig::DEFAULTS_TOML).widgets, w);
}

#[test]
fn items_with_their_places_sizes_and_options() {
    let c = good(
        r#"
[widgets]
grid = 16

[[widgets.item]]
id = "clock-1"
type = "clock"
output = "Dell Inc. DELL U2720Q"
x = 32
y = 80
size = "s"
options = { seconds = true, date = false, hours = "24" }

[[widgets.item]]
id = "launch"
type = "launcher"
output = "DP-1"
x = -10
y = 0
[widgets.item.options]
apps = ["foot", "firefox"]
count = 4
"#,
    );
    let w = &c.widgets;
    assert_eq!(w.grid, 16);
    assert_eq!(w.items.len(), 2);
    let a = &w.items[0];
    assert_eq!(
        (a.id.as_str(), a.kind.as_str(), a.output.as_str()),
        ("clock-1", "clock", "Dell Inc. DELL U2720Q")
    );
    assert_eq!((a.x, a.y, a.size), (32, 80, WidgetSize::S));
    assert_eq!(a.options["seconds"], WidgetOption::Bool(true));
    assert_eq!(a.options["hours"], WidgetOption::Text("24".into()));
    let b = &w.items[1];
    // No size: medium. A place off the left edge is the shell's to fix.
    assert_eq!((b.x, b.size), (-10, WidgetSize::M));
    assert_eq!(
        b.options["apps"],
        WidgetOption::List(vec!["foot".into(), "firefox".into()])
    );
    assert_eq!(b.options["count"], WidgetOption::Int(4));
}

#[test]
fn a_type_this_version_does_not_know_is_kept() {
    let c = good(
        "[[widgets.item]]\nid = \"a\"\ntype = \"steam-games\"\noutput = \"HDMI-A-1\"\nx = 0\ny = 0\noptions = { future = \"x\" }\n",
    );
    assert_eq!(c.widgets.items[0].kind, "steam-games");
    assert_eq!(c.widgets.items[0].options["future"], WidgetOption::Text("x".into()));
}

#[test]
fn what_is_refused_and_where() {
    bad("[widgets]\ngrid = 0", 2, "grid must be between 1 and 64");
    bad("[widgets]\ncolumns = 3", 2, "unknown field `columns`");
    bad(
        "[[widgets.item]]\nid = \"a b\"\ntype = \"clock\"\noutput = \"DP-1\"\nx = 0\ny = 0",
        2,
        "a widget's id",
    );
    bad(
        "[[widgets.item]]\nid = \"a\"\ntype = \"\"\noutput = \"DP-1\"\nx = 0\ny = 0",
        3,
        "a widget's type",
    );
    bad(
        "[[widgets.item]]\nid = \"a\"\ntype = \"clock\"\noutput = \" \"\nx = 0\ny = 0",
        4,
        "must not be empty",
    );
    bad(
        "[[widgets.item]]\nid = \"a\"\ntype = \"clock\"\noutput = \"DP-1\"\nx = 200000\ny = 0",
        5,
        "between -100000 and 100000",
    );
    bad(
        "[[widgets.item]]\nid = \"a\"\ntype = \"clock\"\noutput = \"DP-1\"\nx = 0\ny = 0\nsize = \"huge\"",
        7,
        "unknown variant",
    );
    bad(
        "[[widgets.item]]\nid = \"a\"\ntype = \"clock\"\noutput = \"DP-1\"\nx = 0\ny = 0\nw = 3",
        1,
        "unknown field `w`",
    );
    // Each id once: the second is the one named.
    let two = "[[widgets.item]]\nid = \"a\"\ntype = \"clock\"\noutput = \"DP-1\"\nx = 0\ny = 0\n\n[[widgets.item]]\nid = \"a\"\ntype = \"calendar\"\noutput = \"DP-1\"\nx = 0\ny = 0\n";
    bad(two, 9, "two widgets are called \"a\"");
    // An item missing what places it.
    let e = load("[[widgets.item]]\nid = \"a\"\ntype = \"clock\"\noutput = \"DP-1\"\nx = 0").unwrap_err();
    assert!(e.message.contains("missing field `y`"), "{e}");
    // A component of one's own may still be called `widgets` (a file from
    // before [widgets] keeps loading); it is a scene of its own.
    good("[components]\nwidgets = { scene = \"w.scn\" }");
}

#[test]
fn the_weather_asks_only_when_on_and_told_where() {
    let w = good("[widgets.weather]\nenabled = true").widgets.weather;
    assert!(
        w.enabled && !w.allowed(),
        "on, but nowhere written: still nothing asked"
    );
    let w = good("[widgets.weather]\nenabled = true\nlocation = \"52.52, 13.41\"\nunits = \"imperial\"")
        .widgets
        .weather;
    assert!(w.allowed());
    assert_eq!(w.units, WeatherUnits::Imperial);
    assert!(
        !good("[widgets.weather]\nlocation = \"Berlin\"")
            .widgets
            .weather
            .allowed()
    );
    bad("[widgets.weather]\nlatitude = 52.5", 2, "unknown field `latitude`");
}

#[test]
fn sizes_are_cells_of_the_desktop_grid() {
    assert_eq!(WidgetSize::S.cells(), (2, 2));
    assert_eq!(WidgetSize::M.cells(), (4, 2));
    assert_eq!(WidgetSize::L.cells(), (4, 4));
    assert_eq!(WidgetSize::Xl.cells(), (6, 4));
    assert_eq!("XL".parse::<WidgetSize>(), Ok(WidgetSize::Xl));
    assert!("x".parse::<WidgetSize>().is_err());
    assert_eq!(WidgetSize::L.to_string(), "l");
}
