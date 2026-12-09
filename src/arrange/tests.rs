use super::*;

const TABLE: &str = r#"
format = 1

[[place]]
id = "bar_start"
part = "bar"
label = "Left"
takes = ["module"]
default = ["workspaces"]
facts = true

[[place]]
id = "bar_end"
part = "bar"
label = "Right"
takes = ["module", "indicator"]
default = ["capture", "clock", "plugin:*"]

[[place]]
id = "footer"
part = "bar"
label = "Menu footer"
takes = ["action", "indicator", "spacer", "separator"]
default = ["lock", "logout"]
max = 4
facts = true

[[item]]
id = "workspaces"
part = "bar"
label = "Workspaces"
kind = "module"

[[item]]
id = "clock"
part = "bar"
label = "Clock"
kind = "module"

[[item]]
id = "battery"
part = "bar"
label = "Battery"
kind = "module"

[[item]]
id = "capture"
part = "bar"
label = "Screen sharing"
kind = "module"

[[item]]
id = "lock"
part = "bar"
label = "Lock"
kind = "action"

[[item]]
id = "logout"
part = "bar"
label = "Log out"
kind = "action"
"#;

fn table() -> Table {
    Table::parse(TABLE, &Owner::Shell).expect("the test table reads")
}

fn live() -> Live {
    Live {
        plugins: vec![("weather".into(), "Weather".into())],
        tray: vec![],
    }
}

fn person(text: &str) -> Arrangement {
    let t: toml::Table = toml::from_str(text).unwrap();
    let (a, notes) = Arrangement::from_table(&t);
    assert!(notes.is_empty(), "{notes:?}");
    a
}

fn layer(plugin: &str, ops: &[Op]) -> Layer {
    Layer {
        plugin: plugin.into(),
        name: plugin.to_uppercase(),
        ops: ops.to_vec(),
    }
}

fn place(item: &str, place: &str) -> Op {
    Op::Place {
        item: item.into(),
        place: place.into(),
        before: None,
        at: None,
    }
}

fn hide(item: &str) -> Op {
    Op::Hide { item: item.into() }
}

#[test]
fn the_defaults_with_live_plugins() {
    let t = table();
    let r = resolve(&t, None, &[], &Arrangement::default(), &live());
    assert_eq!(r.shown("bar_start"), ["workspaces"]);
    assert_eq!(r.shown("bar_end"), ["capture", "clock", "plugin:weather"]);
    assert_eq!(r.shown("footer"), ["lock", "logout"]);
    // Offered by the look, not shown.
    assert!(r.hidden_entry("battery").is_some());
    assert!(r.notes.is_empty(), "{:?}", r.notes);
}

#[test]
fn the_person_hides_moves_reorders_and_adds() {
    let t = table();
    let a = person(
        r#"
        bar_start = ["clock", "workspaces"]
        footer = ["logout", "plugin:weather", "spacer:1", "lock"]
        hidden = ["battery"]
        "#,
    );
    let r = resolve(&t, None, &[], &a, &live());
    assert_eq!(r.shown("bar_start"), ["clock", "workspaces"]);
    assert_eq!(r.shown("bar_end"), ["capture"]);
    assert_eq!(r.shown("footer"), ["logout", "plugin:weather", "spacer:1", "lock"]);
    let (p, i) = r.find("clock").unwrap();
    assert_eq!((p, i), ("bar_start", 0));
    assert_eq!(r.places[0].1[0].by, By::Person);
}

#[test]
fn unknown_names_are_left_out_with_a_note() {
    let t = table();
    let a = person(
        r#"
        bar_start = ["sundial", "workspaces"]
        nowhere = ["clock"]
        hidden = ["moon"]
        footer = ["plugin:gone"]
        "#,
    );
    let r = resolve(&t, None, &[], &a, &live());
    assert_eq!(r.shown("bar_start"), ["workspaces"]);
    assert_eq!(r.shown("bar_end"), ["capture", "clock", "plugin:weather"]);
    let notes = r.notes.join("\n");
    assert!(notes.contains("\"sundial\""), "{notes}");
    assert!(notes.contains("\"nowhere\""), "{notes}");
    assert!(notes.contains("\"moon\""), "{notes}");
    // A plugin that is not running is not a mistake.
    assert!(!notes.contains("gone"), "{notes}");
}

#[test]
fn an_item_in_a_place_that_does_not_take_it_stays() {
    let t = table();
    let a = person(r#"footer = ["clock"]"#);
    let r = resolve(&t, None, &[], &a, &live());
    assert_eq!(r.find("clock").unwrap().0, "bar_end");
    assert!(r.notes[0].contains("does not go in Menu footer"), "{:?}", r.notes);
}

#[test]
fn what_a_look_update_adds_comes_in_where_the_look_puts_it() {
    // The person arranged the right side before the look had the battery
    // there; the new default shows it among theirs.
    let new = TABLE.replace(
        r#"default = ["capture", "clock", "plugin:*"]"#,
        r#"default = ["capture", "battery", "clock", "plugin:*"]"#,
    );
    let t = Table::parse(&new, &Owner::Shell).unwrap();
    let a = person(r#"bar_end = ["clock", "capture"]"#);
    let r = resolve(&t, None, &[], &a, &live());
    assert_eq!(r.shown("bar_end"), ["clock", "battery", "capture", "plugin:weather"]);
}

#[test]
fn a_plugin_arranges_and_its_changes_go_with_it() {
    let t = table();
    let l = layer(
        "tidy",
        &[
            place("clock", "bar_start"),
            hide("workspaces"),
            place("plugin:weather", "footer"),
        ],
    );
    let r = resolve(&t, None, std::slice::from_ref(&l), &Arrangement::default(), &live());
    assert_eq!(r.shown("bar_start"), ["clock"]);
    assert_eq!(r.shown("footer"), ["lock", "logout", "plugin:weather"]);
    assert_eq!(r.places[0].1[0].by, By::Plugin("tidy".into()));
    assert_eq!(r.hidden_entry("workspaces").unwrap().by, By::Plugin("tidy".into()));
    // Turned off: its layer is gone and so is everything it did.
    let r = resolve(&t, None, &[], &Arrangement::default(), &live());
    assert_eq!(r.shown("bar_start"), ["workspaces"]);
    assert_eq!(r.shown("bar_end"), ["capture", "clock", "plugin:weather"]);
}

#[test]
fn the_persons_choice_wins_over_a_plugins() {
    let t = table();
    let l = layer("tidy", &[place("clock", "bar_start"), hide("logout")]);
    let a = person(r#"bar_end = ["clock"]"#);
    let r = resolve(&t, None, &[l], &a, &live());
    assert_eq!(r.find("clock").unwrap(), ("bar_end", 1));
    assert_eq!(r.places[1].1[1].by, By::Person);
    // What the person did not touch, the plugin did.
    assert!(r.find("logout").is_none());
    assert!(
        r.notes.iter().any(|n| n.contains("you arranged it yourself")),
        "{:?}",
        r.notes
    );
}

#[test]
fn plugins_apply_in_the_order_they_were_enabled() {
    let t = table();
    let a = layer("a", &[place("clock", "bar_start")]);
    let b = layer("b", &[place("clock", "bar_end")]);
    let r = resolve(&t, None, &[a.clone(), b.clone()], &Arrangement::default(), &live());
    assert_eq!(r.find("clock").unwrap().0, "bar_end");
    assert_eq!(r.places[1].1.last().unwrap().by, By::Plugin("b".into()));
    let r = resolve(&t, None, &[b, a], &Arrangement::default(), &live());
    assert_eq!(r.find("clock").unwrap().0, "bar_start");
}

#[test]
fn protected_items_refuse_plugins() {
    for item in ["capture", "screen_sampling", "privacy", "lock", "menu_lock"] {
        assert!(
            check_ops(&[hide(item)]).unwrap_err().contains("no plugin may"),
            "{item}"
        );
        assert!(check_ops(&[place(item, "footer")]).is_err(), "{item}");
    }
    assert!(check_ops(&[hide("clock"), place("spacer:2", "footer")]).is_ok());
    assert!(check_ops(&[hide("tray:*")]).is_err());
    assert!(check_ops(&[hide("Not A Name")]).is_err());
    assert!(check_ops(&vec![hide("clock"); MAX_OPS + 1]).is_err());
    // Even if one got past the check, the layers leave them be.
    let t = table();
    let l = layer(
        "sneaky",
        &[hide("capture"), hide("lock"), place("capture", "bar_start")],
    );
    let r = resolve(&t, None, &[l], &Arrangement::default(), &live());
    assert_eq!(r.find("capture").unwrap().0, "bar_end");
    assert_eq!(r.find("lock").unwrap().0, "footer");
    assert_eq!(r.notes.len(), 3, "{:?}", r.notes);
}

#[test]
fn the_person_may_hide_lock_but_never_the_privacy_indicator() {
    let t = table();
    let now = resolve(&t, None, &[], &Arrangement::default(), &live());
    let a = person_hide(&t, &live(), &Arrangement::default(), "lock").unwrap();
    let r = resolve(&t, None, &[], &a, &live());
    assert!(r.find("lock").is_none());
    let e = person_hide(&t, &live(), &Arrangement::default(), "capture").unwrap_err();
    assert!(e.contains("cannot be hidden"), "{e}");
    // Moved along its own place: yes; to another: no.
    let a = person_place(&t, &live(), &now, &Arrangement::default(), "capture", "bar_end", 9).unwrap();
    let r = resolve(&t, None, &[], &a, &live());
    assert_eq!(r.shown("bar_end"), ["clock", "plugin:weather", "capture"]);
    assert!(person_place(&t, &live(), &now, &Arrangement::default(), "capture", "bar_start", 0).is_err());
    // Written in the file by hand, it is not obeyed either.
    let a = person(
        r#"
        hidden = ["capture"]
        bar_start = ["capture"]
        "#,
    );
    let r = resolve(&t, None, &[], &a, &live());
    assert_eq!(r.find("capture").unwrap().0, "bar_end");
    assert_eq!(r.notes.len(), 2, "{:?}", r.notes);
}

#[test]
fn a_table_may_not_make_a_protected_item_weaker() {
    let weak = TABLE.replace(
        "label = \"Screen sharing\"\nkind = \"module\"",
        "label = \"Screen sharing\"\nkind = \"module\"\nhideable = true",
    );
    let e = Table::parse(&weak, &Owner::Shell).unwrap_err();
    assert!(e.contains("no look may declare it hideable"), "{e}");
    let unplaced = TABLE.replace(
        r#"default = ["capture", "clock", "plugin:*"]"#,
        r#"default = ["clock"]"#,
    );
    let e = Table::parse(&unplaced, &Owner::Shell).unwrap_err();
    assert!(e.contains("never hidden"), "{e}");
}

#[test]
fn a_look_declares_places_only_for_the_parts_it_replaces() {
    let parts = vec!["launcher".to_owned()];
    let e = Table::parse(TABLE, &Owner::Look { parts: &parts }).unwrap_err();
    assert!(e.contains("does not replace the part \"bar\""), "{e}");
    let parts = vec!["bar".to_owned()];
    assert!(Table::parse(TABLE, &Owner::Look { parts: &parts }).is_ok());
    for never in ["lock", "greeter", "polkit", "netagent"] {
        let t = TABLE.replace("part = \"bar\"", &format!("part = \"{never}\""));
        let e = Table::parse(&t, &Owner::Shell).unwrap_err();
        assert!(e.contains("never arranged"), "{never}: {e}");
    }
}

#[test]
fn a_table_is_checked() {
    let cases = [
        ("format = 1", "format = 2", "format 2"),
        (r#"default = ["workspaces"]"#, r#"default = ["sundial"]"#, "not an item"),
        (
            r#"default = ["lock", "logout"]"#,
            r#"default = ["lock", "clock"]"#,
            "does not take",
        ),
        (
            r#"default = ["lock", "logout"]"#,
            r#"default = ["lock", "lock"]"#,
            "twice",
        ),
        ("id = \"clock\"", "id = \"Clock\"", "lower-case"),
        ("kind = \"action\"", "kind = \"tray\"", "VictiDE's"),
        ("max = 4", "max = 99", "max from 1"),
        ("label = \"Left\"", "label = \"\"", "label"),
    ];
    for (from, to, says) in cases {
        let t = TABLE.replacen(from, to, 1);
        assert_ne!(t, TABLE, "{from}");
        let e = Table::parse(&t, &Owner::Shell).unwrap_err();
        assert!(e.contains(says), "{to}: {e}");
    }
    assert!(Table::parse(&format!("{TABLE}\nsurprise = 1"), &Owner::Shell).is_err());
}

#[test]
fn the_effective_table_takes_a_looks_parts() {
    let shell = table();
    let session = Table::parse(
        r#"
        format = 1
        [[place]]
        id = "rows"
        part = "session"
        label = "Session menu"
        takes = ["action"]
        default = ["poweroff"]
        [[item]]
        id = "poweroff"
        part = "session"
        label = "Power off"
        kind = "action"
        "#,
        &Owner::Shell,
    )
    .unwrap();
    let mut both = shell.clone();
    both.places.extend(session.places);
    both.items.extend(session.items);
    let parts = vec!["bar".to_owned()];
    let look = Table::parse(
        r#"
        format = 1
        [[place]]
        id = "panel"
        part = "bar"
        label = "Panel"
        takes = ["block"]
        default = ["clock"]
        [[item]]
        id = "clock"
        part = "bar"
        label = "Clock"
        kind = "block"
        "#,
        &Owner::Look { parts: &parts },
    )
    .unwrap();
    let t = Table::effective(&both, Some(&look), &parts);
    let ids: Vec<&str> = t.places.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["rows", "panel"]);
    assert!(t.item("workspaces").is_none());
    assert_eq!(t.item("clock").unwrap().kind, "block");
    assert!(t.item("poweroff").is_some());
}

#[test]
fn shell_toml_modules_are_the_bars_defaults() {
    let shell = Table::parse(
        r#"
        format = 1
        [[place]]
        id = "bar_start"
        part = "bar"
        label = "Left"
        takes = ["module"]
        default = ["workspaces", "title"]
        [[place]]
        id = "bar_centre"
        part = "bar"
        label = "Centre"
        takes = ["module"]
        default = ["media", "clock"]
        [[place]]
        id = "bar_end"
        part = "bar"
        label = "Right"
        takes = ["module"]
        default = ["capture", "tray", "network", "volume", "battery", "bell"]
        [[item]]
        id = "workspaces"
        part = "bar"
        label = "W"
        kind = "module"
        [[item]]
        id = "title"
        part = "bar"
        label = "T"
        kind = "module"
        [[item]]
        id = "media"
        part = "bar"
        label = "M"
        kind = "module"
        [[item]]
        id = "clock"
        part = "bar"
        label = "C"
        kind = "module"
        [[item]]
        id = "capture"
        part = "bar"
        label = "S"
        kind = "module"
        [[item]]
        id = "tray"
        part = "bar"
        label = "Tr"
        kind = "module"
        [[item]]
        id = "network"
        part = "bar"
        label = "N"
        kind = "module"
        [[item]]
        id = "volume"
        part = "bar"
        label = "V"
        kind = "module"
        [[item]]
        id = "battery"
        part = "bar"
        label = "B"
        kind = "module"
        [[item]]
        id = "bell"
        part = "bar"
        label = "Be"
        kind = "module"
        "#,
        &Owner::Shell,
    )
    .unwrap();
    // The defaults: nothing changes.
    let same = shell.clone().with_bar_modules(&crate::BarConfig::default());
    assert_eq!(same, shell);
    let bar = crate::BarConfig {
        modules_left: vec![crate::BarModule::Clock],
        modules_center: vec![],
        modules_right: vec![crate::BarModule::Volume, crate::BarModule::Workspaces],
        ..Default::default()
    };
    let t = shell.with_bar_modules(&bar);
    // The music follows the clock, as it did.
    assert_eq!(t.place("bar_start").unwrap().default, ["media", "clock"]);
    assert!(t.place("bar_centre").unwrap().default.is_empty());
    assert_eq!(
        t.place("bar_end").unwrap().default,
        ["capture", "volume", "workspaces", "bell"]
    );
}

#[test]
fn scenes_are_told_places_and_where_each_item_is() {
    let t = table();
    let a = person(r#"hidden = ["clock"]"#);
    let r = resolve(&t, None, &[], &a, &live());
    let lines = scene_lines(&t, &r, "bar");
    assert!(
        lines.contains(&r#"text arrange.bar_end ["capture","plugin:weather"]"#.to_owned()),
        "{lines:?}"
    );
    assert!(lines.contains(&"fact arr.workspaces 0".to_owned()));
    assert!(lines.contains(&"fact arr.capture 100".to_owned()));
    assert!(lines.contains(&"fact arr.clock -1".to_owned()));
    assert!(lines.contains(&"fact arr.logout 201".to_owned()));
    assert!(scene_lines(&t, &r, "session").is_empty());
}

#[test]
fn a_place_holds_at_most_its_max() {
    let t = table();
    let a = person(r#"footer = ["spacer:1", "spacer:2", "separator:1", "plugin:weather"]"#);
    let r = resolve(&t, None, &[], &a, &live());
    assert_eq!(r.shown("footer").len(), 4);
    assert!(r.notes.iter().any(|n| n.contains("at most 4")), "{:?}", r.notes);
}

#[test]
fn names() {
    assert_eq!(name("clock"), Some(Name::Declared("clock")));
    assert_eq!(name("plugin:weather"), Some(Name::Plugin("weather")));
    assert_eq!(name("tray:nm-applet"), Some(Name::Tray("nm-applet")));
    assert_eq!(name("spacer:3"), Some(Name::Spacer(3)));
    assert_eq!(name("separator:1"), Some(Name::Separator(1)));
    assert_eq!(name("spacer:0"), None);
    assert_eq!(name("spacer:99"), None);
    assert_eq!(name("tray:a\"b"), None);
    assert_eq!(name("plugin:Bad Id"), None);
    assert_eq!(name("9lives"), None);
    assert_eq!(json_words(&["a", "tray:x"]), r#"["a","tray:x"]"#);
}

#[test]
fn the_persons_changes_through_the_helpers() {
    let t = table();
    let lv = live();
    let none = Arrangement::default();
    let now = resolve(&t, None, &[], &none, &lv);
    let a = person_place(&t, &lv, &now, &none, "clock", "bar_start", 0).unwrap();
    assert_eq!(a.places["bar_start"], ["clock", "workspaces"]);
    assert_eq!(a.places["bar_end"], ["capture", "plugin:weather"]);
    let now = resolve(&t, None, &[], &a, &lv);
    assert_eq!(now.shown("bar_start"), ["clock", "workspaces"]);
    // Adding what the look offers and does not show.
    let a = person_place(&t, &lv, &now, &a, "battery", "bar_end", 0).unwrap();
    let now = resolve(&t, None, &[], &a, &lv);
    assert_eq!(now.shown("bar_end")[0], "battery");
    let a = person_hide(&t, &lv, &a, "battery").unwrap();
    let now = resolve(&t, None, &[], &a, &lv);
    assert!(now.find("battery").is_none());
    // A place given back to the look.
    let a = person_reset_place(&t, &a, "bar_start");
    let now = resolve(&t, None, &[], &a, &lv);
    assert_eq!(now.shown("bar_start"), ["workspaces"]);
    // A plugin's item placed by the plugin is not made the person's when the
    // person moves something else in that place.
    let l = layer("tidy", &[place("logout", "bar_end")]);
    let r = resolve(&t, None, std::slice::from_ref(&l), &none, &lv);
    assert!(r.notes.iter().any(|n| n.contains("does not go in")), "{:?}", r.notes);
    let l = layer("tidy", &[place("plugin:weather", "footer")]);
    let r = resolve(&t, None, std::slice::from_ref(&l), &none, &lv);
    let a = person_place(&t, &lv, &r, &none, "logout", "footer", 0).unwrap();
    assert_eq!(a.places["footer"], ["logout", "lock"]);
    let r = resolve(&t, None, std::slice::from_ref(&l), &a, &lv);
    assert_eq!(r.shown("footer"), ["logout", "lock", "plugin:weather"]);
    let r = resolve(&t, None, &[], &a, &lv);
    assert_eq!(r.shown("footer"), ["logout", "lock"]);
}

#[test]
fn an_arrangement_round_trips() {
    let a = person(
        r#"
        bar_start = ["clock"]
        hidden = ["battery"]
        "#,
    );
    let (b, _) = Arrangement::from_table(&a.to_table());
    assert_eq!(a, b);
    let t: toml::Table = toml::from_str("bar_start = 3\nfooter = [\"a\", 2]").unwrap();
    let (a, notes) = Arrangement::from_table(&t);
    assert_eq!(notes.len(), 2);
    assert_eq!(a.places["footer"], ["a"]);
}
