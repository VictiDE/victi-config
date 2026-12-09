//! The settings that are lists (`victi_config::settings::lists`): values
//! added, moved and taken out; the entries of a list of tables, each with a
//! page of fields, and new ones; every change written as a person's would
//! be and read back the same.

use std::collections::BTreeMap;
use std::fs;

use toml::Value;
use victi_config::settings::catalog::Page;
use victi_config::settings::iface::{self, Context, Row};
use victi_config::settings::lists;
use victi_config::settings::store::Store;

fn row(store: &Store, id: &str) -> Row {
    iface::row(store, id, &Context::default()).unwrap_or_else(|| panic!("no row {id}"))
}

fn values(r: &Row) -> Vec<String> {
    r.items.iter().map(|i| iface::show(&i.value)).collect()
}

#[test]
fn the_keyboard_layouts_are_a_list() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path());
    let r = row(&store, "kb_layouts");
    assert_eq!((r.kind, r.ordered), ("list", true));
    assert_eq!(values(&r), ["us"]);
    lists::add(&mut store, "kb_layouts", "de:nodeadkeys").unwrap();
    lists::add(&mut store, "kb_layouts", "fr").unwrap();
    assert!(lists::add(&mut store, "kb_layouts", "fr").is_err(), "twice");
    assert!(lists::add(&mut store, "kb_layouts", "not a layout").is_err());
    assert_eq!(values(&row(&store, "kb_layouts")), ["us", "de:nodeadkeys", "fr"]);
    let text = fs::read_to_string(dir.path().join("limen.toml")).unwrap();
    assert!(
        text.contains("layout = \"us,de,fr\"") && text.contains("variant = \",nodeadkeys,\""),
        "{text}"
    );
    lists::move_to(&mut store, "kb_layouts", 2, 0).unwrap();
    assert_eq!(values(&row(&store, "kb_layouts")), ["fr", "us", "de:nodeadkeys"]);
    lists::remove(&mut store, "kb_layouts", 2).unwrap();
    let text = fs::read_to_string(dir.path().join("limen.toml")).unwrap();
    assert!(
        text.contains("layout = \"fr,us\"") && !text.contains("variant"),
        "{text}"
    );
    lists::remove(&mut store, "kb_layouts", 0).unwrap();
    assert!(
        lists::remove(&mut store, "kb_layouts", 0).is_err(),
        "the last one stays"
    );
    // The switch key: one of xkb's grp options, or none.
    let ctx = Context::default();
    iface::set(&mut store, "kb_switch", "grp:alt_shift_toggle", &ctx).unwrap();
    let text = fs::read_to_string(dir.path().join("limen.toml")).unwrap();
    assert!(text.contains("options = \"grp:alt_shift_toggle\""), "{text}");
    assert!(iface::set(&mut store, "kb_switch", "ctrl:nocaps", &ctx).is_err());
    iface::reset(&mut store, "kb_switch", &ctx).unwrap();
    let text = fs::read_to_string(dir.path().join("limen.toml")).unwrap();
    assert!(!text.contains("options"), "{text}");
}

#[test]
fn lists_of_values_start_from_their_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path());
    let left = values(&row(&store, "bar_left"));
    assert!(!left.is_empty());
    assert!(!row(&store, "bar_left").add.is_empty(), "the modules to add from");
    lists::add(&mut store, "bar_left", "battery").unwrap();
    let mut want = left.clone();
    want.push("battery".into());
    assert_eq!(values(&row(&store, "bar_left")), want);
    lists::move_to(&mut store, "bar_left", want.len() - 1, 0).unwrap();
    assert_eq!(values(&row(&store, "bar_left"))[0], "battery");
    assert!(
        lists::add(&mut store, "bar_left", "kettle").is_err(),
        "victi-config refuses a module it does not know"
    );
    lists::add(&mut store, "dock_pinned", "foot").unwrap();
    lists::add(&mut store, "column_presets", "75%").unwrap();
    let p: Vec<f64> = row(&store, "column_presets")
        .items
        .iter()
        .map(|i| i.value.as_float().unwrap())
        .collect();
    assert!(p.windows(2).all(|w| w[0] < w[1]) && p.contains(&0.75), "{p:?}");
    lists::add(&mut store, "layout_cycle", "grid").ok();
    lists::reset(&mut store, "bar_left").unwrap().unwrap();
    assert_eq!(values(&row(&store, "bar_left")), left);
}

#[test]
fn window_rules_are_records_with_a_page_each() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path());
    let ctx = Context::default();
    let page = iface::rows(&store, Page::Rules, &ctx);
    let r = page.iter().find(|r| r.id == "rules").unwrap();
    assert_eq!((r.kind, r.record.as_str(), r.items.len()), ("records", "rules", 0));
    // A new one: its fields with what is typed so far.
    let draft: BTreeMap<String, String> = lists::draft(r#"{ app_id = "foot", floating = "true" }"#).unwrap();
    let fields = lists::record_rows(&store, "rules:new", &draft, &ctx).unwrap();
    let app = fields.iter().find(|f| f.id == "rules:new:app_id").unwrap();
    assert_eq!(app.value, Some(Value::String("foot".into())));
    assert!(
        lists::add(&mut store, "rules", r#"{ floating = "yes" }"#).is_err(),
        "a rule matches something"
    );
    lists::add(&mut store, "rules", r#"{ app_id = "foot", floating = "yes" }"#).unwrap();
    lists::add(&mut store, "rules", r#"{ title = "*Preferences*", size = "800x600" }"#).unwrap();
    let r = row(&store, "rules");
    assert_eq!(r.items.len(), 2);
    assert!(
        r.items[0].label.contains("foot") && r.items[0].help.contains("Float"),
        "{:?}",
        r.items[0]
    );
    // A field set on the entry's page, as any row.
    iface::set(&mut store, "rules:1:workspace", "2", &ctx).unwrap();
    let f = iface::row(&store, "rules:1:workspace", &ctx).unwrap();
    assert_eq!(f.value, Some(Value::String("2".into())));
    assert!(iface::set(&mut store, "rules:1:size", "big", &ctx).is_err());
    iface::set(&mut store, "rules:1:floating", "Yes", &ctx).unwrap();
    iface::set(&mut store, "rules:1:floating", "Leave", &ctx).unwrap();
    let text = fs::read_to_string(dir.path().join("metator.toml")).unwrap();
    assert!(
        text.contains("workspace = 2") && text.contains("size = [800, 600]"),
        "{text}"
    );
    lists::move_to(&mut store, "rules", 1, 0).unwrap();
    assert!(row(&store, "rules").items[0].label.contains("Preferences"));
    lists::remove(&mut store, "rules", 0).unwrap();
    assert_eq!(row(&store, "rules").items.len(), 1);
    assert!(text.lines().count() < 20, "only the rules: {text}");
}

#[test]
fn a_shortcut_is_added_and_what_it_does_changed() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path());
    let ctx = Context::default();
    let n = |store: &Store| {
        iface::rows(store, Page::Shortcuts, &ctx)
            .iter()
            .filter(|r| r.id.starts_with("bind:"))
            .count()
    };
    let before = n(&store);
    let page = iface::rows(&store, Page::Shortcuts, &ctx);
    assert_eq!(page.iter().find(|r| r.kind == "records").unwrap().record, "bindings");
    // A new one: its keys, what it does, and its command.
    let draft = lists::draft(r#"{ action = "spawn" }"#).unwrap();
    let f = lists::record_rows(&store, "bindings:new", &draft, &ctx).unwrap();
    assert!(f.iter().any(|r| r.id == "bindings:new:command"), "{f:?}");
    assert!(
        lists::add(
            &mut store,
            "bindings",
            r#"{ chord = "Super+Ctrl+Alt+F8", action = "spawn" }"#
        )
        .is_err(),
        "a command is needed"
    );
    lists::add(
        &mut store,
        "bindings",
        r#"{ chord = "Super+Ctrl+Alt+F8", action = "spawn", command = "foot -e htop" }"#,
    )
    .unwrap();
    assert_eq!(n(&store), before + 1, "every default kept, the new one added");
    let text = fs::read_to_string(dir.path().join("metator.toml")).unwrap();
    assert!(text.contains(r#"command = ["foot", "-e", "htop"]"#), "{text}");
    let taken = lists::add(
        &mut store,
        "bindings",
        r#"{ chord = "Super+Ctrl+Alt+F8", action = "close-window" }"#,
    );
    assert!(taken.unwrap_err().starts_with("conflict"));
    // Its page: what it does changed to an action that needs a workspace.
    let rows = iface::rows(&store, Page::Shortcuts, &ctx);
    let mine = rows
        .iter()
        .find(|r| r.value == Some(Value::String("Super+Ctrl+Alt+F8".into())))
        .unwrap();
    let rec = mine.record.clone();
    assert!(rec.starts_with("bindings:"), "{rec}");
    let f = lists::record_rows(&store, &rec, &BTreeMap::new(), &ctx).unwrap();
    assert!(f.iter().any(|r| r.kind == "binding") && f.iter().any(|r| r.id == format!("{rec}:command")));
    iface::set(&mut store, &format!("{rec}:action"), "focus-workspace", &ctx).unwrap();
    let f = lists::record_rows(&store, &rec, &BTreeMap::new(), &ctx).unwrap();
    assert!(!f.iter().any(|r| r.id == format!("{rec}:command")));
    let ws = f.iter().find(|r| r.id == format!("{rec}:workspace")).unwrap();
    assert_eq!(ws.value, Some(Value::String("1".into())));
    iface::set(&mut store, &format!("{rec}:workspace"), "4", &ctx).unwrap();
    let text = fs::read_to_string(dir.path().join("metator.toml")).unwrap();
    assert!(!text.contains("foot") && text.contains("workspace = 4"), "{text}");
    let i: usize = rec.trim_start_matches("bindings:").parse().unwrap();
    lists::remove(&mut store, "bindings", i).unwrap();
    assert_eq!(n(&store), before);
}

/// After a shortcut is added (the whole list written), only it carries the
/// dot of a changed value: not a default that does what another default
/// does with other keys (Print and Super+Shift+S both take a screenshot of
/// an area). Taking out one of those two shows it as Not set; the dot of
/// the added one puts the defaults back, which are without it.
#[test]
fn after_a_shortcut_is_added_only_it_is_changed() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path());
    let ctx = Context::default();
    let changed = |store: &Store| -> Vec<String> {
        iface::rows(store, Page::Shortcuts, &ctx)
            .into_iter()
            .filter(|r| r.kind == "binding" && r.modified)
            .map(|r| format!("{} {}", r.label, r.shown))
            .collect()
    };
    assert!(changed(&store).is_empty(), "{:?}", changed(&store));
    lists::add(
        &mut store,
        "bindings",
        r#"{ chord = "Ctrl+Alt+K", action = "spawn", command = "foot --title Notes" }"#,
    )
    .unwrap();
    let now = changed(&store);
    assert_eq!(now.len(), 1, "{now:?}");
    assert!(now[0].contains("Ctrl + Alt + K"), "{now:?}");
    // The second of the two screenshot defaults, taken out: Not set, with
    // its own keys as its default; the first keeps its keys and no dot.
    let rows = iface::rows(&store, Page::Shortcuts, &ctx);
    let second = rows
        .iter()
        .find(|r| r.value == Some(Value::String("Super+Shift+S".into())))
        .unwrap();
    iface::set(&mut store, &second.id, "", &ctx).unwrap();
    let rows = iface::rows(&store, Page::Shortcuts, &ctx);
    let unset = rows.iter().find(|r| r.id.starts_with("unbound:")).unwrap();
    assert_eq!(unset.default, Some(Value::String("Super+Shift+S".into())), "{unset:?}");
    assert!(
        rows.iter()
            .any(|r| r.value == Some(Value::String("Print".into())) && !r.modified)
    );
    // The added one's dot: the defaults are without it.
    let mine = rows
        .iter()
        .find(|r| r.value == Some(Value::String("Ctrl+Alt+K".into())))
        .unwrap();
    iface::reset(&mut store, &mine.id, &ctx).unwrap();
    let rows = iface::rows(&store, Page::Shortcuts, &ctx);
    assert!(!rows.iter().any(|r| r.value == Some(Value::String("Ctrl+Alt+K".into()))));
}

/// A new rule's typed fields give examples in their own units: pixels for a
/// blur and a corner, a share for an opacity, none for a pattern.
#[test]
fn a_rules_fields_give_examples_in_their_units() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path());
    let ctx = Context::default();
    let fields = lists::record_rows(&store, "rules:new", &BTreeMap::new(), &ctx).unwrap();
    let ex = |k: &str| {
        fields
            .iter()
            .find(|f| f.id == format!("rules:new:{k}"))
            .unwrap_or_else(|| panic!("no field {k}"))
            .placeholder
            .clone()
    };
    for (k, want) in [
        ("blur", "16"),
        ("corner", "12"),
        ("opacity", "0.9"),
        ("inactive_opacity", "0.8"),
        ("dim", "0.3"),
        ("column_width", "0.5"),
        ("workspace", "2"),
        ("size", "800x600"),
        ("output", "DP-1"),
        ("app_id", ""),
    ] {
        assert_eq!(ex(k), want, "{k}");
    }
    // Each example is a value the field takes.
    let mut store = store;
    lists::add(
        &mut store,
        "rules",
        r#"{ app_id = "foot", blur = "16", corner = "12", opacity = "0.9", inactive_opacity = "0.8", dim = "0.3", column_width = "0.5" }"#,
    )
    .unwrap();
}
