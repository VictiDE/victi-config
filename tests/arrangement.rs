//! A look's places as rows of the settings interface (Appearance,
//! "Arrange"): shown, hidden, moved, added and reset as a person does in
//! Settings or through `victi-shell msg settings`, written to
//! `[look.arrangement.ID]` and read back; a plugin's changes shown with
//! its name; refusals said.

use std::fs;

use victi_config::arrange::{Arrangement, Layer, Live, Op, Owner, Table};
use victi_config::settings::arrangement::{self, ArrangeContext};
use victi_config::settings::catalog::Page;
use victi_config::settings::iface::{self, Context, Row};
use victi_config::settings::store::Store;

const TABLE: &str = r#"
format = 1

[[place]]
id = "panel_start"
part = "bar"
group = "Panel"
label = "Start"
takes = ["block"]
default = ["launcher", "pager"]

[[place]]
id = "panel_end"
part = "bar"
group = "Panel"
label = "End"
takes = ["block"]
default = ["clock"]

[[place]]
id = "status"
part = "bar"
label = "Status"
takes = ["indicator"]
default = ["capture", "volume", "plugin:*"]

[[place]]
id = "menu_footer"
part = "bar"
label = "Menu footer"
takes = ["action", "indicator", "spacer"]
default = ["menu_lock", "shutdown"]

[[item]]
id = "launcher"
part = "bar"
label = "Applications"
kind = "block"

[[item]]
id = "pager"
part = "bar"
label = "Workspaces"
kind = "block"

[[item]]
id = "clock"
part = "bar"
label = "Clock"
kind = "block"

[[item]]
id = "capture"
part = "bar"
label = "Screen sharing"
kind = "indicator"

[[item]]
id = "volume"
part = "bar"
label = "Volume"
kind = "indicator"

[[item]]
id = "menu_lock"
part = "bar"
label = "Lock"
kind = "action"

[[item]]
id = "shutdown"
part = "bar"
label = "Shut down"
kind = "action"
"#;

fn ctx(layers: Vec<Layer>) -> Context {
    let table = Table::parse(
        TABLE,
        &Owner::Look {
            parts: &["bar".to_owned()],
        },
    )
    .unwrap();
    Context {
        arrange: Some(ArrangeContext {
            look: "org.example.panel".into(),
            name: "Panel".into(),
            table,
            look_default: None,
            layers,
            live: Live {
                plugins: vec![("weather".into(), "Weather".into())],
                tray: vec![],
            },
        }),
        ..Default::default()
    }
}

fn row(store: &Store, id: &str, ctx: &Context) -> Row {
    iface::row(store, id, ctx).unwrap_or_else(|| panic!("no row {id}"))
}

fn shown(r: &Row) -> Vec<String> {
    r.items.iter().map(|i| iface::show(&i.value)).collect()
}

fn file(dir: &std::path::Path) -> String {
    fs::read_to_string(dir.join("victi.toml")).unwrap_or_default()
}

#[test]
fn the_places_are_rows_of_appearance() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path());
    let c = ctx(vec![]);
    let rows = iface::rows(&store, Page::Appearance, &c);
    let ids: Vec<&str> = rows
        .iter()
        .filter(|r| r.section == "Arrange")
        .map(|r| r.id.as_str())
        .collect();
    assert_eq!(
        ids,
        [
            "arrange:panel_start",
            "arrange:panel_end",
            "arrange:status",
            "arrange:menu_footer",
            "arrange:hidden"
        ]
    );
    let r = row(&store, "arrange:panel_start", &c);
    assert_eq!((r.kind, r.ordered, r.label.as_str()), ("list", true, "Panel: Start"));
    assert_eq!(shown(&r), ["launcher", "pager"]);
    assert_eq!(r.items[0].label, "Applications");
    assert!(!r.modified);
    let r = row(&store, "arrange:status", &c);
    assert_eq!(shown(&r), ["capture", "volume", "plugin:weather"]);
    // Without places (a shell look, or a caller that does not know them):
    // none of these rows.
    let none = iface::rows(&store, Page::Appearance, &Context::default());
    assert!(!none.iter().any(|r| r.id.starts_with("arrange:")));
    // The bar's modules are arranged with the rest.
    let bar = iface::rows(&store, Page::Bar, &c);
    assert!(!bar.iter().any(|r| r.id == "bar_left"));
    assert!(
        iface::rows(&store, Page::Bar, &Context::default())
            .iter()
            .any(|r| r.id == "bar_left")
    );
}

#[test]
fn hide_move_add_and_reset() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path());
    let c = ctx(vec![]);
    // The clock hidden.
    arrangement::remove(&mut store, &c, "arrange:panel_end", 0).unwrap();
    assert!(shown(&row(&store, "arrange:panel_end", &c)).is_empty());
    assert_eq!(shown(&row(&store, "arrange:hidden", &c)), ["clock"]);
    let text = file(dir.path());
    assert!(
        text.contains("org.example.panel") && text.contains("hidden = [\"clock\"]"),
        "{text}"
    );
    // The pager moved to the end, first.
    arrangement::add(&mut store, &c, "arrange:panel_end", "pager 0").unwrap();
    assert_eq!(shown(&row(&store, "arrange:panel_start", &c)), ["launcher"]);
    assert_eq!(shown(&row(&store, "arrange:panel_end", &c)), ["pager"]);
    let r = row(&store, "arrange:panel_end", &c);
    assert_eq!(r.items[0].help, "Placed by you");
    assert!(r.modified);
    // A plugin's indicator added to the menu's footer, and a space.
    let r = row(&store, "arrange:menu_footer", &c);
    assert!(r.add.iter().any(|a| a.value == "plugin:weather"), "{:?}", r.add);
    assert!(r.add.iter().any(|a| a.value == "spacer:1"), "{:?}", r.add);
    assert!(!r.add.iter().any(|a| a.value == "clock"), "a block does not go there");
    arrangement::add(&mut store, &c, "arrange:menu_footer", "plugin:weather").unwrap();
    arrangement::add(&mut store, &c, "arrange:menu_footer", "spacer:1 0").unwrap();
    assert_eq!(
        shown(&row(&store, "arrange:menu_footer", &c)),
        ["spacer:1", "menu_lock", "shutdown", "plugin:weather"]
    );
    assert_eq!(shown(&row(&store, "arrange:status", &c)), ["capture", "volume"]);
    // Along a place.
    arrangement::move_to(&mut store, &c, "arrange:menu_footer", 3, 1).unwrap();
    assert_eq!(
        shown(&row(&store, "arrange:menu_footer", &c)),
        ["spacer:1", "plugin:weather", "menu_lock", "shutdown"]
    );
    // A spacer taken out is gone, not hidden.
    arrangement::remove(&mut store, &c, "arrange:menu_footer", 0).unwrap();
    assert!(!shown(&row(&store, "arrange:hidden", &c)).contains(&"spacer:1".to_owned()));
    // Shown again from Not shown: where the look has it.
    arrangement::remove(&mut store, &c, "arrange:hidden", 0).unwrap();
    assert_eq!(shown(&row(&store, "arrange:panel_end", &c)), ["clock", "pager"]);
    // One place back as the look has it.
    iface::reset(&mut store, "arrange:panel_end", &c).unwrap();
    assert_eq!(shown(&row(&store, "arrange:panel_start", &c)), ["launcher", "pager"]);
    // Everything, at once.
    iface::reset(&mut store, "arrange", &c).unwrap();
    assert_eq!(
        shown(&row(&store, "arrange:menu_footer", &c)),
        ["menu_lock", "shutdown"]
    );
    let text = file(dir.path());
    assert!(!text.contains("org.example.panel"), "{text}");
}

#[test]
fn refusals_say_why() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path());
    let c = ctx(vec![]);
    let e = arrangement::remove(&mut store, &c, "arrange:status", 0).unwrap_err();
    assert!(e.contains("cannot be hidden"), "{e}");
    let e = arrangement::add(&mut store, &c, "arrange:panel_start", "capture").unwrap_err();
    assert!(e.contains("does not go in"), "{e}");
    let e = arrangement::add(&mut store, &c, "arrange:panel_start", "sundial").unwrap_err();
    assert!(e.contains("no \"sundial\""), "{e}");
    let e = arrangement::add(&mut store, &c, "arrange:nowhere", "clock").unwrap_err();
    assert!(e.contains("no place"), "{e}");
    // The person may hide Lock (a plugin may not).
    arrangement::remove(&mut store, &c, "arrange:menu_footer", 0).unwrap();
    assert_eq!(shown(&row(&store, "arrange:menu_footer", &c)), ["shutdown"]);
    // Without places to arrange.
    let e = arrangement::add(&mut store, &Context::default(), "arrange:status", "volume").unwrap_err();
    assert!(e.contains("no places"), "{e}");
    // Names the look does not have, written by hand: kept in the file, left
    // out with a note.
    fs::write(
        dir.path().join("victi.toml"),
        "version = 1\n[look.arrangement.\"org.example.panel\"]\npanel_start = [\"sundial\", \"pager\"]\n",
    )
    .unwrap();
    store.reload();
    let rows = iface::rows(&store, Page::Appearance, &c);
    let note = rows
        .iter()
        .find(|r| r.kind == "note" && r.section == "Arrange")
        .expect("a note");
    assert!(note.help.contains("\"sundial\""), "{}", note.help);
    // What the hand-written list does not name keeps its own position.
    assert_eq!(shown(&row(&store, "arrange:panel_start", &c)), ["launcher", "pager"]);
}

#[test]
fn a_plugins_changes_say_whose_and_the_persons_win() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path());
    let layer = Layer {
        plugin: "tidy".into(),
        name: "Tidy".into(),
        ops: vec![
            Op::Place {
                item: "volume".into(),
                place: "menu_footer".into(),
                before: None,
                at: None,
            },
            Op::Hide { item: "pager".into() },
        ],
    };
    let c = ctx(vec![layer]);
    let r = row(&store, "arrange:menu_footer", &c);
    assert_eq!(shown(&r), ["menu_lock", "shutdown", "volume"]);
    assert_eq!(r.items[2].help, "Moved by Tidy");
    assert_eq!(row(&store, "arrange:hidden", &c).items[0].help, "Moved by Tidy");
    // The person puts the pager back: theirs wins, for as long as they say.
    arrangement::add(&mut store, &c, "arrange:panel_start", "pager").unwrap();
    assert_eq!(shown(&row(&store, "arrange:panel_start", &c)), ["launcher", "pager"]);
    // The plugin turned off: its change undone, the person's kept.
    let off = ctx(vec![]);
    assert_eq!(
        shown(&row(&store, "arrange:menu_footer", &off)),
        ["menu_lock", "shutdown"]
    );
    let (mine, _) = arrangement::person(&store, "org.example.panel");
    assert_eq!(mine.places["panel_start"], ["launcher", "pager"]);
    assert_eq!(
        mine,
        Arrangement {
            places: mine.places.clone(),
            hidden: vec![]
        }
    );
}

#[test]
fn the_shell_tells_settings_the_context_and_it_reads_back() {
    let layer = Layer {
        plugin: "tidy".into(),
        name: "Tidy".into(),
        ops: vec![Op::Hide { item: "pager".into() }],
    };
    let c = ctx(vec![layer]).arrange.unwrap();
    let text = c.to_text();
    let back = ArrangeContext::from_text(&text).expect("reads back");
    assert_eq!(back, c);
    // What is not one: nothing.
    assert!(ArrangeContext::from_text("look = 3").is_none());
    assert!(ArrangeContext::from_text("").is_none());
    // The edit a change writes, and its words, before it is written.
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path());
    let (op, what) = arrangement::plan(
        &store,
        &c,
        &arrangement::Change::Add {
            id: "arrange:hidden".into(),
            item: "clock".into(),
            at: 0,
        },
    )
    .unwrap();
    assert_eq!(what, "Arrange: Clock hidden");
    assert!(format!("{op:?}").contains("clock"), "{op:?}");
    let e = arrangement::plan(
        &store,
        &c,
        &arrangement::Change::Add {
            id: "arrange:hidden".into(),
            item: "capture".into(),
            at: 0,
        },
    )
    .unwrap_err();
    assert!(e.contains("cannot be hidden"), "{e}");
}
