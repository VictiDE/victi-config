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
    // The default layout alone again: not written.
    let text = fs::read_to_string(dir.path().join("limen.toml")).unwrap();
    assert!(!text.contains("layout"), "{text}");
    assert_eq!(values(&row(&store, "kb_layouts")), ["us"]);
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

/// A person's own rules (not written by Settings) all taken out: the file
/// says `rules = []`, and the password managers' defaults do not come back.
#[test]
fn the_last_of_a_person_s_own_rules_taken_out_leaves_none() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("metator.toml"),
        "version = 1\n\n[[rules]]\napp_id = \"mpv\"\nfloating = true\n",
    )
    .unwrap();
    let mut store = Store::open(dir.path());
    assert_eq!(row(&store, "rules").items.len(), 1);
    lists::remove(&mut store, "rules", 0).unwrap();
    assert_eq!(row(&store, "rules").items.len(), 0);
    let text = fs::read_to_string(dir.path().join("metator.toml")).unwrap();
    assert!(text.contains("rules = []"), "{text}");
}

#[test]
fn window_rules_are_records_with_a_page_each() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path());
    let ctx = Context::default();
    // The default rules (the password managers, secret) are listed.
    let n = victi_config::SECRET_APPS.len();
    let page = iface::rows(&store, Page::Rules, &ctx);
    let r = page.iter().find(|r| r.id == "rules").unwrap();
    assert_eq!((r.kind, r.record.as_str(), r.items.len()), ("records", "rules", n));
    assert!(r.items[0].help.contains("Secret"), "{:?}", r.items[0]);
    // A new one: its fields with what is typed so far.
    let draft: BTreeMap<String, String> = lists::draft(r#"{ app_id = "foot", floating = "true" }"#).unwrap();
    let fields = lists::record_rows(&store, "rules:new", &draft, &ctx).unwrap();
    let app = fields.iter().find(|f| f.id == "rules:new:app_id").unwrap();
    assert_eq!(app.value, Some(Value::String("foot".into())));
    assert!(fields.iter().any(|f| f.id == "rules:new:secret"));
    assert!(
        lists::add(&mut store, "rules", r#"{ floating = "yes" }"#).is_err(),
        "a rule matches something"
    );
    lists::add(&mut store, "rules", r#"{ app_id = "foot", floating = "yes" }"#).unwrap();
    lists::add(&mut store, "rules", r#"{ title = "*Preferences*", size = "800x600" }"#).unwrap();
    let r = row(&store, "rules");
    // The first change wrote the whole list: the defaults, then the new.
    assert_eq!(r.items.len(), n + 2);
    assert!(
        r.items[n].label.contains("foot") && r.items[n].help.contains("Float"),
        "{:?}",
        r.items[n]
    );
    // A field set on the entry's page, as any row.
    iface::set(&mut store, &format!("rules:{}:workspace", n + 1), "2", &ctx).unwrap();
    let f = iface::row(&store, &format!("rules:{}:workspace", n + 1), &ctx).unwrap();
    assert_eq!(f.value, Some(Value::String("2".into())));
    assert!(iface::set(&mut store, &format!("rules:{}:size", n + 1), "big", &ctx).is_err());
    iface::set(&mut store, &format!("rules:{}:floating", n + 1), "Yes", &ctx).unwrap();
    iface::set(&mut store, &format!("rules:{}:floating", n + 1), "Leave", &ctx).unwrap();
    let text = fs::read_to_string(dir.path().join("metator.toml")).unwrap();
    assert!(
        text.contains("workspace = 2") && text.contains("size = [800, 600]"),
        "{text}"
    );
    assert_eq!(
        text.lines().filter(|l| l.trim() == "[[rules]]").count(),
        n + 2,
        "{text}"
    );
    assert!(text.contains("secret = true"), "{text}");
    lists::move_to(&mut store, "rules", n + 1, 0).unwrap();
    assert!(row(&store, "rules").items[0].label.contains("Preferences"));
    lists::remove(&mut store, "rules", 0).unwrap();
    assert_eq!(row(&store, "rules").items.len(), n + 1);
    // Every rule taken out: none, not the defaults again.
    for _ in 0..=n {
        lists::remove(&mut store, "rules", 0).unwrap();
    }
    assert_eq!(row(&store, "rules").items.len(), 0);
    let text = fs::read_to_string(dir.path().join("metator.toml")).unwrap();
    assert!(text.contains("rules = []"), "{text}");
    // And one added again goes into it.
    lists::add(&mut store, "rules", r#"{ app_id = "foot", secret = "yes" }"#).unwrap();
    assert_eq!(row(&store, "rules").items.len(), 1);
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

/// A list in the file replaces every default, so the first change of a
/// shortcut writes the whole default list. Once the list says what the
/// defaults say again (the added one removed, a changed one reset, a
/// removed default bound again at the end), it leaves the file: the file is
/// what it was, and the defaults apply.
#[test]
fn a_list_that_is_the_defaults_again_leaves_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("metator.toml");
    let before = "# mine\nmode = \"stacking\"\n";
    fs::write(&path, before).unwrap();
    let mut store = Store::open(dir.path());
    let ctx = Context::default();
    let read = || fs::read_to_string(&path).unwrap();
    let find = |store: &Store, chord: &str| -> Row {
        iface::rows(store, Page::Shortcuts, &ctx)
            .into_iter()
            .find(|r| r.value == Some(Value::String(chord.into())))
            .unwrap_or_else(|| panic!("no shortcut {chord}"))
    };

    // Added and removed.
    lists::add(
        &mut store,
        "bindings",
        r#"{ chord = "Ctrl+Alt+K", action = "spawn", command = "foot" }"#,
    )
    .unwrap();
    let written = read();
    assert!(
        written.matches("[[bindings]]").count() > 20,
        "the whole list is written"
    );
    let rec = find(&store, "Ctrl+Alt+K").record;
    let i: usize = rec.trim_start_matches("bindings:").parse().unwrap();
    lists::remove(&mut store, "bindings", i).unwrap();
    assert_eq!(read(), before, "the list is the defaults again: not in the file");

    // A default's keys changed and reset.
    let first = iface::rows(&store, Page::Shortcuts, &ctx)
        .into_iter()
        .find(|r| r.id.starts_with("bind:"))
        .unwrap();
    let r = iface::set(&mut store, &first.id, "Super+Ctrl+Alt+F9", &ctx).unwrap();
    assert!(read().contains("[[bindings]]"));
    iface::reset(&mut store, &r.id, &ctx).unwrap();
    assert_eq!(read(), before);

    // A default taken out and bound again: written at the end of the list,
    // which is the same list.
    let first = iface::rows(&store, Page::Shortcuts, &ctx)
        .into_iter()
        .find(|r| r.id.starts_with("bind:"))
        .unwrap();
    iface::set(&mut store, &first.id, "", &ctx).unwrap();
    assert!(read().contains("[[bindings]]"));
    let unset = iface::rows(&store, Page::Shortcuts, &ctx)
        .into_iter()
        .find(|r| r.id.starts_with("unbound:"))
        .unwrap();
    iface::reset(&mut store, &unset.id, &ctx).unwrap();
    assert_eq!(read(), before);
    let now = iface::rows(&store, Page::Shortcuts, &ctx);
    assert!(!now.iter().any(|r| r.modified || r.id.starts_with("unbound:")));

    // A list that differs stays whole.
    iface::set(&mut store, &first.id, "", &ctx).unwrap();
    lists::add(
        &mut store,
        "bindings",
        r#"{ chord = "Ctrl+Alt+K", action = "spawn", command = "foot" }"#,
    )
    .unwrap();
    let rec = find(&store, "Ctrl+Alt+K").record;
    let i: usize = rec.trim_start_matches("bindings:").parse().unwrap();
    lists::remove(&mut store, "bindings", i).unwrap();
    assert!(read().contains("[[bindings]]"), "one default is still left out");
}

/// The same for a list of values: the column widths with one added and
/// taken out again are the default ones, and the key leaves the file. In
/// another order a list is another list, and stays.
#[test]
fn a_list_of_values_that_is_the_default_again_leaves_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path());
    let presets = values(&row(&store, "column_presets"));
    assert!(presets.len() > 1, "{presets:?}");
    lists::add(&mut store, "column_presets", "75%").unwrap();
    let metator = dir.path().join("metator.toml");
    let text = fs::read_to_string(&metator).unwrap();
    assert!(text.contains("presets"), "{text}");
    let at = row(&store, "column_presets")
        .items
        .iter()
        .position(|i| i.value.as_float() == Some(0.75))
        .unwrap();
    lists::remove(&mut store, "column_presets", at).unwrap();
    let text = fs::read_to_string(&metator).unwrap();
    assert!(!text.contains("presets"), "{text}");
    assert_eq!(values(&row(&store, "column_presets")), presets);

    // A list that is empty by default.
    let shell = dir.path().join("shell.toml");
    let pinned = values(&row(&store, "dock_pinned"));
    lists::add(&mut store, "dock_pinned", "foot").unwrap();
    assert!(fs::read_to_string(&shell).unwrap().contains("pinned"));
    lists::remove(&mut store, "dock_pinned", pinned.len()).unwrap();
    let text = fs::read_to_string(&shell).unwrap();
    assert!(!text.contains("pinned"), "{text}");

    // Moved: the order is the person's.
    let left = values(&row(&store, "bar_left"));
    assert!(left.len() > 1, "{left:?}");
    lists::move_to(&mut store, "bar_left", 0, 1).unwrap();
    assert!(fs::read_to_string(&shell).unwrap().contains("modules_left"));
    lists::move_to(&mut store, "bar_left", 1, 0).unwrap();
    let text = fs::read_to_string(&shell).unwrap();
    assert!(!text.contains("modules_left"), "{text}");
    assert_eq!(values(&row(&store, "bar_left")), left);
}

/// A list the person wrote notes in is theirs: it stays in the file even
/// when it says what the defaults say.
#[test]
fn a_list_with_the_person_s_comments_stays() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("metator.toml");
    let mut store = Store::open(dir.path());
    lists::add(
        &mut store,
        "bindings",
        r#"{ chord = "Ctrl+Alt+K", action = "spawn", command = "foot" }"#,
    )
    .unwrap();
    let text = fs::read_to_string(&path).unwrap();
    let at = text.match_indices("\n[[bindings]]\n").nth(1).unwrap().0 + 1;
    let noted = format!("{}# my own note\n{}", &text[..at], &text[at..]);
    fs::write(&path, noted).unwrap();
    store.reload();
    let n = text.matches("\n[[bindings]]\n").count();
    lists::remove(&mut store, "bindings", n - 1).unwrap();
    let now = fs::read_to_string(&path).unwrap();
    assert_eq!(now.matches("\n[[bindings]]\n").count(), n - 1, "{now}");
    assert!(now.contains("# my own note"));

    // A list of values with a note on its line.
    let shell = dir.path().join("shell.toml");
    let empty = "version = 2\n[dock]\npinned = [] # none yet\n";
    fs::write(&shell, empty).unwrap();
    store.reload();
    lists::add(&mut store, "dock_pinned", "foot").unwrap();
    lists::remove(&mut store, "dock_pinned", 0).unwrap();
    assert_eq!(fs::read_to_string(&shell).unwrap(), empty);
}
