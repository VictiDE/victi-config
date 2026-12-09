//! The settings interface (`victi_config::settings::iface`): every row of
//! every page read, set to another valid value and read again; values
//! outside a row's range or choices refused; shortcuts changed, refused on
//! a conflict and taken; every setting of the catalogue reachable.

use std::fs;

use toml::Value;
use victi_config::settings::catalog::{Page, SETTINGS};
use victi_config::settings::iface::{self, Context, Row};
use victi_config::settings::store::Store;

fn rows(store: &Store) -> Vec<Row> {
    Page::ALL
        .into_iter()
        .flat_map(|p| iface::rows(store, p, &Context::default()))
        .collect()
}

/// Values worth trying for a row, the current one left out.
fn candidates(r: &Row) -> Vec<String> {
    let cur = r.value.clone();
    let mut out: Vec<String> = match r.kind {
        "toggle" => vec![if cur == Some(Value::Boolean(true)) { "off" } else { "on" }.into()],
        "choice" => r.choices.iter().map(|c| c.value.clone()).collect(),
        "number" | "slider" => {
            let (min, max, step) = (r.min.unwrap(), r.max.unwrap(), r.step.unwrap());
            let f = |x: f64| {
                if r.decimals == 0 && (step.fract() == 0.0) {
                    format!("{}", x.round() as i64)
                } else {
                    format!("{x}")
                }
            };
            vec![f(min), f(max), f(min + step), f(max - step)]
        }
        "colour" => vec!["#123456".into(), "#abcdef".into()],
        "words" => vec!["foot -e htop".into(), "true".into()],
        "text" => vec![
            "#123456".into(),
            "07:30".into(),
            "Test Sans".into(),
            "shot-%H%M.png".into(),
            "/tmp".into(),
            "%H:%M".into(),
            "foot".into(),
            "victi".into(),
            "Adwaita".into(),
            "Berlin".into(),
        ],
        "binding" => vec!["Super+Ctrl+Alt+F9".into()],
        _ => vec![],
    };
    out.retain(|c| {
        let as_value = match r.kind {
            "toggle" => Some(Value::Boolean(c == "on")),
            "choice" | "text" | "colour" | "binding" => Some(Value::String(c.clone())),
            _ => None,
        };
        let same_number = match (&cur, c.parse::<f64>()) {
            (Some(Value::Integer(n)), Ok(f)) => (*n as f64 - f).abs() < 1e-9,
            (Some(Value::Float(n)), Ok(f)) => (n - f).abs() < 1e-9,
            _ => false,
        };
        !same_number && (as_value.is_none() || as_value != cur)
    });
    out
}

#[test]
fn every_row_of_every_page_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path());
    let ctx = Context::default();
    let all = rows(&store);
    assert!(all.len() > 150, "{} rows", all.len());
    let mut changed = 0;
    // Lists have their own orders (tests/lists.rs).
    for r in all
        .iter()
        .filter(|r| !matches!(r.kind, "note" | "open" | "list" | "records"))
    {
        if r.id == "gpu" {
            // Nothing reads it: refused, saying so.
            let e = iface::set(&mut store, &r.id, "software", &ctx).unwrap_err();
            assert!(e.contains("software"), "{e}");
            continue;
        }
        let before = iface::row(&store, &r.id, &ctx).unwrap().value;
        let mut errors = Vec::new();
        let mut done = false;
        for c in candidates(r) {
            match iface::set(&mut store, &r.id, &c, &ctx) {
                Ok(now) => {
                    let again = iface::row(&store, &now.id, &ctx).expect("the row is there after it was set");
                    assert_eq!(again.value, now.value, "{}: what set answers is what is read", r.id);
                    assert_ne!(again.value, before, "{}: {c} changed nothing", r.id);
                    if !r.file.is_empty() {
                        let text = fs::read_to_string(dir.path().join(r.file)).unwrap();
                        let parsed: toml::Table = text.parse().unwrap();
                        if r.kind != "binding" {
                            let mut v = Some(&Value::Table(parsed.clone()));
                            for k in r.key.split('.') {
                                v = v.and_then(|v| v.get(k));
                            }
                            assert!(v.is_some(), "{}: {} not in {}", r.id, r.key, r.file);
                        }
                    }
                    changed += 1;
                    done = true;
                    // And back, so later rows meet the defaults.
                    iface::reset(&mut store, &now.id, &ctx).unwrap();
                    break;
                }
                Err(e) => errors.push(format!("{c}: {e}")),
            }
        }
        assert!(done, "{} ({}) took none of its candidates: {errors:?}", r.id, r.kind);
    }
    assert!(changed > 150, "{changed} rows changed");
}

#[test]
fn values_outside_a_row_s_range_or_choices_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path());
    let ctx = Context::default();
    let bad = [
        ("font_size", "500"),
        ("font_size", "ten"),
        ("scheme", "purple"),
        ("accent", "red"),
        ("tp_natural", "maybe"),
        ("nope", "1"),
    ];
    for (id, v) in bad {
        assert!(iface::set(&mut store, id, v, &ctx).is_err(), "{id} = {v} was taken");
    }
    assert!(
        !dir.path().join("victi.toml").exists(),
        "nothing written for a refused value"
    );
    // A number between two steps is put on the nearer one.
    let r = iface::set(&mut store, "font_size", "11.3", &ctx).unwrap();
    assert!(r.value.is_some());
}

#[test]
fn a_set_keeps_the_file_s_comments_and_writes_only_its_key() {
    let dir = tempfile::tempdir().unwrap();
    let text = "# mine\n[appearance]\nscheme = \"dark\" # at night\naccent = \"#5b8def\"\n";
    fs::write(dir.path().join("victi.toml"), text).unwrap();
    let mut store = Store::open(dir.path());
    let r = iface::set(&mut store, "scheme", "Light", &Context::default()).unwrap();
    assert_eq!(r.value, Some(Value::String("light".into())));
    let now = fs::read_to_string(dir.path().join("victi.toml")).unwrap();
    assert_eq!(now, text.replace("\"dark\"", "\"light\""));
}

/// A home with no files: the first change of each file writes its header,
/// `version` and that one key; the rest keep their defaults. A shortcut is
/// the exception the format makes: a `[[bindings]]` list replaces every
/// default, so its first change writes the whole list.
#[test]
fn a_first_change_in_a_new_home_writes_only_that_key() {
    let ctx = Context::default();
    for (id, value, file) in [
        ("scheme", "light", "victi.toml"),
        ("font_size", "12", "victi.toml"),
        ("tp_natural", "on", "limen.toml"),
        ("bar_position", "bottom", "shell.toml"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(dir.path());
        if iface::row(&store, id, &ctx).is_none() {
            continue;
        }
        iface::set(&mut store, id, value, &ctx).unwrap();
        let text = fs::read_to_string(dir.path().join(file)).unwrap();
        assert!(text.lines().count() < 14, "{id}: {text}");
        assert!(text.contains("\nversion = "), "{id}: {text}");
        let keys = text
            .lines()
            .filter(|l| !l.starts_with('#') && l.contains(" = ") && !l.starts_with("version"))
            .count();
        assert_eq!(keys, 1, "{id}: {text}");
    }
    // Every row of every page set once in a new home of its own: each file
    // written stays short (no default copied), shortcuts aside.
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path());
    for r in rows(&store)
        .into_iter()
        .filter(|r| r.enabled && !r.id.starts_with("bind:") && !r.id.starts_with("unbound:"))
    {
        let Some(c) = candidates(&r).into_iter().next() else {
            continue;
        };
        let d = tempfile::tempdir().unwrap();
        let mut s = Store::open(d.path());
        if iface::set(&mut s, &r.id, &c, &ctx).is_err() {
            continue;
        }
        for f in ["victi.toml", "metator.toml", "limen.toml", "shell.toml"] {
            if let Ok(t) = fs::read_to_string(d.path().join(f)) {
                assert!(t.lines().count() < 20, "{} wrote {f}:\n{t}", r.id);
            }
        }
    }
}

/// A text left empty says what empty means, never an empty box; its field
/// still starts empty (the value is none), with an example to type.
#[test]
fn an_empty_text_says_what_empty_means() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path());
    let ctx = Context::default();
    for (id, shown) in [("gpu", "Automatic"), ("effects_shader", "None")] {
        let r = iface::row(&store, id, &ctx).unwrap();
        assert_eq!(r.shown, shown, "{id}");
        assert!(
            r.value.as_ref().and_then(Value::as_str).unwrap_or("").is_empty(),
            "{id}"
        );
        assert!(!r.placeholder.is_empty(), "{id}");
    }
    for r in rows(&store) {
        if matches!(r.kind, "text" | "words") {
            assert!(!r.shown.is_empty(), "{} shows nothing", r.id);
        }
    }
}

#[test]
fn a_file_changed_elsewhere_is_read_before_a_set() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path());
    let ctx = Context::default();
    iface::set(&mut store, "scheme", "light", &ctx).unwrap();
    let path = dir.path().join("victi.toml");
    let t = fs::read_to_string(&path).unwrap().replace("light", "dark");
    fs::write(&path, &t).unwrap();
    iface::set(&mut store, "font_size", "12", &ctx).unwrap();
    let now = fs::read_to_string(&path).unwrap();
    assert!(now.contains("scheme = \"dark\""), "{now}");
}

#[test]
fn shortcuts_change_refuse_a_conflict_and_take_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path());
    let ctx = Context::default();
    let shortcuts = iface::rows(&store, Page::Shortcuts, &ctx);
    let b: Vec<&Row> = shortcuts.iter().filter(|r| r.id.starts_with("bind:")).collect();
    assert!(b.len() > 20);
    let first = b[0].clone();
    let second = b[1].clone();
    let taken = second.value.clone().unwrap();
    let e = iface::set(&mut store, &first.id, taken.as_str().unwrap(), &ctx).unwrap_err();
    assert!(e.starts_with("conflict: "), "{e}");
    let r = iface::set(&mut store, &first.id, "Super+Ctrl+Alt+F9", &ctx).unwrap();
    assert_eq!(r.value, Some(Value::String("Super+Ctrl+Alt+F9".into())));
    assert_eq!(r.label, first.label);
    // The whole default list is written the first time, the one changed.
    let text = fs::read_to_string(dir.path().join("metator.toml")).unwrap();
    assert!(text.contains("Super+Ctrl+Alt+F9"));
    let n = iface::rows(&store, Page::Shortcuts, &ctx)
        .iter()
        .filter(|r| r.id.starts_with("bind:"))
        .count();
    assert_eq!(n, b.len(), "every other default stays bound");
    // Taken: the other one loses its keys (it is then "Not set").
    let r = iface::set_binding(&mut store, &r.id, taken.as_str().unwrap(), true, &ctx).unwrap();
    assert_eq!(r.value, Some(taken.clone()));
    let rows = iface::rows(&store, Page::Shortcuts, &ctx);
    assert!(
        rows.iter()
            .any(|x| x.id.starts_with("unbound:") && x.label == second.label)
    );
    // Reset: its default keys again.
    let back = iface::reset(&mut store, &r.id, &ctx).unwrap();
    assert_eq!(back.value, first.value);
}

#[test]
fn every_setting_of_the_catalogue_is_reachable_once() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path());
    let ids = iface::ids(&store, &Context::default());
    for s in SETTINGS {
        assert_eq!(
            ids.iter().filter(|i| *i == s.id).count(),
            1,
            "{} is reachable once",
            s.id
        );
    }
    let mut seen = std::collections::BTreeSet::new();
    for i in &ids {
        assert!(seen.insert(i), "{i} twice");
    }
    let pages = iface::pages(&store, &Context::default());
    assert_eq!(pages.len(), Page::ALL.len());
    assert!(pages.iter().all(|p| p.rows > 0), "{pages:?}");
}

#[test]
fn a_broken_file_makes_its_rows_say_why_and_refuses_a_set() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("limen.toml"), "[input.touchpad]\nnatural_scroll = 3\n").unwrap();
    let mut store = Store::open(dir.path());
    let ctx = Context::default();
    let r = iface::row(&store, "tp_natural", &ctx).unwrap();
    assert!(!r.enabled && r.why.contains("limen.toml"), "{r:?}");
    assert!(iface::set(&mut store, "tp_natural", "on", &ctx).is_err());
}

/// A look's `[shell.owns]`: the rows it has a control of its own for say
/// which of its pages has it, wherever they are read (a page, one row, the
/// answer to a set); the others say nothing, and the value is still set
/// and read as before.
#[test]
fn rows_a_look_has_a_control_for_name_its_page() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path());
    let ctx = Context {
        shell_look: Some("Glassy".into()),
        owns: [("accent", "Theme"), ("open:appearance:pictures", "Wallpaper")]
            .into_iter()
            .map(|(a, b)| (a.to_owned(), b.to_owned()))
            .collect(),
        ..Context::default()
    };
    let page = iface::rows(&store, Page::Appearance, &ctx);
    let owner = |id: &str| page.iter().find(|r| r.id == id).map(|r| r.owner.clone());
    assert_eq!(owner("accent").as_deref(), Some("Theme"));
    assert_eq!(owner("open:appearance:pictures").as_deref(), Some("Wallpaper"));
    assert_eq!(owner("scheme").as_deref(), Some(""));
    assert_eq!(iface::row(&store, "accent", &ctx).unwrap().owner, "Theme");
    let r = iface::set(&mut store, "accent", "#3f7fbf", &ctx).unwrap();
    assert_eq!((r.owner.as_str(), r.shown.as_str()), ("Theme", "#3f7fbf"));
    assert_eq!(iface::row(&store, "accent", &Context::default()).unwrap().owner, "");
}

/// The notes a look shows on its own pages speak from inside it: never
/// "the look's settings show these", which are the page they are on.
#[test]
fn a_look_s_notes_speak_from_inside_it() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path());
    let ctx = Context {
        shell_look: Some("Glassy".into()),
        ..Context::default()
    };
    for page in Page::ALL {
        for r in iface::rows(&store, page, &ctx).iter().filter(|r| r.kind == "note") {
            assert!(!r.help.contains("settings show"), "{}: {}", page.id(), r.help);
            assert!(!r.help.contains("'s own settings"), "{}: {}", page.id(), r.help);
            assert!(!r.help.contains("(a shell look)"), "{}: {}", page.id(), r.help);
        }
    }
    let n = iface::rows(&store, Page::Windows, &ctx);
    assert_eq!(n[0].kind, "note");
}

/// The applied look's own options (its `[options]`, the schema plugins
/// use): rows `look:ID:KEY` of Appearance while it is applied, under its
/// name, kept under `[look.options.ID]` in victi.toml, set and reset as
/// other rows; none for a look without options.
#[test]
fn a_look_s_own_options_are_rows_of_appearance() {
    use victi_config::look::manifest::Manifest;
    let m = Manifest::parse(
        "[look]\nid = \"org.example.plain\"\nname = \"Plain\"\nversion = \"1.0.0\"\nkind = \"parts\"\n\
         [parts.bar]\nscene = \"bar/bar.scn\"\n\
         [options.titles]\nkind = \"toggle\"\nlabel = \"Titles on task buttons\"\ndefault = true\n\
         [options.glass]\nkind = \"toggle\"\nlabel = \"See-through panel\"\nhelp = \"The wallpaper shows through\"\ndefault = false\n\
         [options.position]\nkind = \"choice\"\nlabel = \"Position\"\ndefault = \"bottom\"\n\
         choices = [{ value = \"bottom\", label = \"Bottom\" }, { value = \"top\", label = \"Top\" }]\n\
         [options.height]\nkind = \"number\"\nlabel = \"Height\"\nmin = 28\nmax = 64\nunit = \"px\"\ndefault = 44\n",
    )
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("victi.toml"), "[look]\nid = \"org.example.plain\"\n").unwrap();
    let mut store = Store::open(dir.path());
    let none = Context::default();
    assert!(
        iface::rows(&store, Page::Appearance, &none)
            .iter()
            .all(|r| !r.id.starts_with("look:"))
    );
    let ctx = Context::default().with_look_options("org.example.plain", "Plain", &m.options);
    let mine: Vec<Row> = iface::rows(&store, Page::Appearance, &ctx)
        .into_iter()
        .filter(|r| r.id.starts_with("look:"))
        .collect();
    assert_eq!(
        mine.iter()
            .map(|r| (r.id.as_str(), r.kind, r.value.clone()))
            .collect::<Vec<_>>(),
        [
            ("look:org.example.plain:glass", "toggle", Some(Value::Boolean(false))),
            ("look:org.example.plain:height", "number", Some(Value::Integer(44))),
            (
                "look:org.example.plain:position",
                "choice",
                Some(Value::String("bottom".into()))
            ),
            ("look:org.example.plain:titles", "toggle", Some(Value::Boolean(true))),
        ]
    );
    assert_eq!(mine[0].help, "The wallpaper shows through");
    assert_eq!(mine[0].section, "Plain");
    assert_eq!(mine[0].page, "appearance");
    assert_eq!(mine[0].file, "victi.toml");
    assert_eq!(mine[2].choices.len(), 2);

    let r = iface::set(&mut store, "look:org.example.plain:titles", "off", &ctx).unwrap();
    assert_eq!(r.value, Some(Value::Boolean(false)));
    assert!(r.modified);
    iface::set(&mut store, "look:org.example.plain:position", "Top", &ctx).unwrap();
    iface::set(&mut store, "look:org.example.plain:height", "36", &ctx).unwrap();
    let text = fs::read_to_string(dir.path().join("victi.toml")).unwrap();
    let c: victi_config::SharedConfig = toml::from_str(&text).unwrap();
    let kept = &c.look.options["org.example.plain"];
    assert_eq!(kept["titles"], Value::Boolean(false));
    assert_eq!(kept["position"], Value::String("top".into()));
    assert_eq!(kept["height"], Value::Integer(36));
    assert!(
        iface::values(&store, &ctx)
            .iter()
            .any(|(id, _)| id == "look:org.example.plain:titles")
    );
    assert!(iface::row(&store, "look:org.example.plain:height", &ctx).is_some_and(|r| r.shown == "36 px"));

    let r = iface::reset(&mut store, "look:org.example.plain:titles", &ctx).unwrap();
    assert_eq!(r.value, Some(Value::Boolean(true)));
    assert!(!r.modified);
    assert!(iface::set(&mut store, "look:org.example.plain:nothing", "on", &ctx).is_err());
    assert!(iface::set(&mut store, "look:org.example.plain:titles", "maybe", &ctx).is_err());
    assert!(iface::set(&mut store, "look:org.example.plain:height", "200", &ctx).is_err());
    assert!(iface::set(&mut store, "look:org.example.plain:position", "left", &ctx).is_err());
}
