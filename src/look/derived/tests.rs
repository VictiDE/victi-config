//! Derived looks: base manifests, chains, components' versions, refusals.

use std::path::{Path, PathBuf};

use super::*;
use crate::look::Origin;

fn write(dir: &Path, rel: &str, text: &str) {
    let p = dir.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

const PANEL: &str = r#"
[look]
id = "panel"
name = "Panel"
version = "1.2.0"
kind = "parts"

[parts.bar]
scene = "bar/bar.scn"
services = ["clock"]

[options.position]
kind = "choice"
label = "Where"
default = "bottom"
choices = [{ value = "bottom", label = "Bottom" }, { value = "top", label = "Top" }]

[options.titles]
kind = "toggle"
label = "Titles"
default = false

[style.tokens]
radius_island = 4
bar_height = 44

[lock]
face = "face/lock.scn"
"#;

const PLACES: &str = r#"
format = 1
[[place]]
id = "panel_end"
part = "bar"
label = "End"
takes = ["block"]
default = ["clock", "peek"]
[[item]]
id = "clock"
part = "bar"
label = "Clock"
kind = "block"
[[item]]
id = "peek"
part = "bar"
label = "Desktop"
kind = "block"
[[extension]]
id = "clock"
part = "bar"
label = "Clock"
file = "bar/parts/clock.scn"
component = "PanelClock"
inputs = ["w: number", "h: number", "time: text"]
version = 2
width = 120
height = 44
"#;

fn panel(root: &Path) -> PathBuf {
    let d = root.join("panel");
    write(&d, "look.toml", PANEL);
    write(&d, "places.toml", PLACES);
    write(&d, "bar/bar.scn", "scene Bar { }\n");
    write(&d, "bar/parts/clock.scn", "library PanelClock { }\n");
    write(&d, "face/lock.scn", "scene Face { }\n");
    d
}

const TOP: &str = r##"
[look]
id = "panel-top"
name = "Panel, on top"
version = "1.0.0"
kind = "derived"

[base]
id = "panel"
version = ">=1.0.0, <2.0.0"

[base.options]
position = "top"
titles = true

[style.tokens]
radius_island = 8

[style.palette]
border_active = "#7aa2f7"

[arrangement]
panel_end = ["clock"]
hidden = ["peek"]

[components.clock]
version = 2
file = "parts/clock.scn"
"##;

fn top(root: &Path, text: &str) -> PathBuf {
    let d = root.join("panel-top");
    write(&d, "look.toml", text);
    write(&d, "parts/clock.scn", "library PanelClock { }\n");
    d
}

fn finder(root: PathBuf) -> impl Fn(&str) -> Result<Look, String> {
    move |id: &str| {
        let d = root.join(id);
        if d.join("look.toml").is_file() {
            Look::load(&d, Origin::User)
        } else {
            Err(format!("no look \"{id}\" is installed"))
        }
    }
}

#[test]
fn a_derived_look_names_its_base_and_carries_only_what_it_changes() {
    let m = Manifest::parse(TOP).unwrap();
    assert_eq!(m.look.kind, Kind::Derived);
    assert_eq!(m.base.as_ref().unwrap().id, "panel");
    assert_eq!(m.components["clock"].version, 2);
    // No base: refused; a base on another kind: refused.
    let e = Manifest::parse(&TOP.replace(
        "[base]\nid = \"panel\"\nversion = \">=1.0.0, <2.0.0\"\n\n[base.options]",
        "[x]",
    ))
    .unwrap_err();
    assert!(e.contains("x") || e.contains("base"), "{e}");
    let e = Manifest::parse(&TOP.replace("kind = \"derived\"", "kind = \"style\"")).unwrap_err();
    assert!(e.contains("only a derived look has a base"), "{e}");
    // A bad range, its own options, parts of its own, motion: refused.
    for (from, to, why) in [
        (">=1.0.0, <2.0.0", "one", "base.version"),
        (
            "[style.tokens]",
            "[options.x]\nkind = \"toggle\"\nlabel = \"X\"\ndefault = true\n[style.tokens]",
            "no [options]",
        ),
        (
            "[style.tokens]",
            "[parts.bar]\nscene = \"b/bar.scn\"\n[style.tokens]",
            "replaces no part",
        ),
        (
            "[style.tokens]",
            "[style.motion]\nopen = \"o.wgsl\"\n[style.tokens]",
            "[style.motion]",
        ),
        ("version = 2\n", "version = 0\n", "from 1"),
        ("file = \"parts/clock.scn\"", "file = \"../clock.scn\"", "not a scene"),
        ("hidden = [\"peek\"]", "hidden = [1]", "arrangement"),
    ] {
        let e = Manifest::parse(&TOP.replace(from, to)).unwrap_err();
        assert!(e.contains(why), "{to}: {e}");
    }
    // A table a derived look does not carry.
    assert!(
        check_tables(&format!(
            "{TOP}\n[[suggest]]\nfile = \"shell.toml\"\nkey = \"bar.position\"\nvalue = \"top\"\n"
        ))
        .unwrap_err()
        .contains("carries only")
    );
    assert!(
        check_tables(&TOP.replace("[style.palette]", "[style.fonts]"))
            .unwrap_err()
            .contains("style.fonts")
    );
    check_tables(TOP).unwrap();
}

#[test]
fn a_derived_look_is_its_base_with_its_values_over_them() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("looks");
    panel(&root);
    let d = top(&root, TOP);
    let l = Look::load(&d, Origin::User).unwrap();
    let (merged, info) = resolve(&l, &finder(root.clone())).unwrap();
    let m = Manifest::parse(&merged).unwrap();
    // Its own name and id, its base's kind and parts.
    assert_eq!(m.look.id, "panel-top");
    assert_eq!(m.look.kind, Kind::Parts);
    assert!(m.parts.contains_key("bar"));
    // Its tokens over the base's, the base's others kept.
    assert_eq!(m.style.tokens["radius_island"].as_integer(), Some(8));
    assert_eq!(m.style.tokens["bar_height"].as_integer(), Some(44));
    assert!(m.style.palette.contains_key("border_active"));
    // The base's options with its defaults.
    assert_eq!(m.options["position"].default.as_str(), Some("top"));
    assert_eq!(m.options["titles"].default.as_bool(), Some(true));
    // The base's face, as it has none.
    assert_eq!(m.lock.face.as_deref(), Some("face/lock.scn"));
    assert_eq!(info.base(), ("panel", "1.2.0"));
    assert_eq!(info.components["clock"], (2, d.join("parts/clock.scn")));
    assert_eq!(info.arrangement.places["panel_end"], vec!["clock".to_owned()]);
    assert_eq!(info.arrangement.hidden, vec!["peek".to_owned()]);

    // Put together: the base's files and its own, never the base's folder
    // written; the component left for the tree. Both installed: each has
    // its package's record, which is neither's content.
    write(&root.join("panel"), "files.sha256", "a  bar/bar.scn\n");
    write(&d, "files.sha256", "b  look.toml\n");
    let run = t.path().join("run");
    let dir = compose(&l, &merged, &info, &run).unwrap();
    assert!(dir.join("bar/bar.scn").is_file() && dir.join("face/lock.scn").is_file());
    assert!(!dir.join("files.sha256").exists());
    assert!(!dir.join("parts/clock.scn").exists());
    assert_eq!(
        Manifest::parse(&fs::read_to_string(dir.join("look.toml")).unwrap()).unwrap(),
        m
    );
    assert_eq!(compose(&l, &merged, &info, &run).unwrap(), dir, "made once");
    assert_eq!(fs::read_to_string(root.join("panel/look.toml")).unwrap(), PANEL);

    // The components against the base's extension points.
    let table = Table::load(
        &root.join("panel"),
        &crate::arrange::Owner::Look { parts: &["bar".into()] },
    )
    .unwrap();
    check_components("Panel, on top", &info, &table).unwrap();
}

#[test]
fn an_extension_point_of_another_version_is_refused_and_the_base_stays() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("looks");
    let p = panel(&root);
    let d = top(&root, TOP);
    let l = Look::load(&d, Origin::User).unwrap();
    // The base updated: its clock's point is version 3 now.
    write(&p, "places.toml", &PLACES.replace("version = 2", "version = 3"));
    let (_, info) = resolve(&l, &finder(root.clone())).unwrap();
    let table = Table::load(&p, &crate::arrange::Owner::Look { parts: &["bar".into()] }).unwrap();
    let e = check_components("Panel, on top", &info, &table).unwrap_err();
    assert!(
        e.contains("version 2") && e.contains("version 3") && e.contains("Panel 1.2.0"),
        "{e}"
    );
    // A point the base does not have.
    let (_, mut other) = resolve(&l, &finder(root.clone())).unwrap();
    other.components.clear();
    other
        .components
        .insert("task_item".into(), (1, d.join("parts/clock.scn")));
    assert!(
        check_components("Panel, on top", &other, &table)
            .unwrap_err()
            .contains("no such extension point")
    );
}

#[test]
fn a_base_missing_or_outside_the_range_is_said() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("looks");
    let d = top(&root, TOP);
    let l = Look::load(&d, Origin::User).unwrap();
    let r = resolve(&l, &finder(root.clone())).unwrap_err();
    assert!(r.why.contains("not installed"), "{}", r.why);
    assert_eq!(r.base, None, "nothing to fall back to");
    let p = panel(&root);
    write(&p, "look.toml", &PANEL.replace("1.2.0", "2.0.0"));
    let r = resolve(&l, &finder(root.clone())).unwrap_err();
    assert!(
        r.why.contains(">=1.0.0, <2.0.0") && r.why.contains("2.0.0 is installed"),
        "{}",
        r.why
    );
    assert_eq!(r.base.as_deref(), Some("panel"), "the base is applied instead");
    // An option the base does not have.
    write(&p, "look.toml", PANEL);
    let d = top(&root, &TOP.replace("titles = true", "nothing = 1"));
    let l = Look::load(&d, Origin::User).unwrap();
    let r = resolve(&l, &finder(root)).unwrap_err();
    assert!(r.why.contains("no option \"nothing\""), "{}", r.why);
}

#[test]
fn chains_stop_at_two() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("looks");
    panel(&root);
    top(&root, TOP);
    let two = TOP
        .replace("id = \"panel-top\"", "id = \"panel-top-red\"")
        .replace("id = \"panel\"", "id = \"panel-top\"")
        .replace("[components.clock]\nversion = 2\nfile = \"parts/clock.scn\"\n", "")
        .replace("border_active = \"#7aa2f7\"", "border_active = \"#ff0000\"");
    let d2 = root.join("panel-top-red");
    write(&d2, "look.toml", &two);
    let l2 = Look::load(&d2, Origin::User).unwrap();
    let (merged, info) = resolve(&l2, &finder(root.clone())).unwrap();
    let m = Manifest::parse(&merged).unwrap();
    assert_eq!(info.chain.len(), 3);
    assert_eq!(m.style.palette["border_active"].dark(), "#ff0000");
    assert_eq!(
        m.style.tokens["radius_island"].as_integer(),
        Some(8),
        "the first's value stays"
    );
    assert_eq!(info.components["clock"].0, 2, "the first's component");
    // A third on top: refused.
    let three = two
        .replace("id = \"panel-top-red\"", "id = \"panel-top-red-2\"")
        .replace("id = \"panel-top\"", "id = \"panel-top-red\"");
    let d3 = root.join("panel-top-red-2");
    write(&d3, "look.toml", &three);
    let l3 = Look::load(&d3, Origin::User).unwrap();
    let r = resolve(&l3, &finder(root)).unwrap_err();
    assert!(r.why.contains("more than 2 looks"), "{}", r.why);
}

#[test]
fn a_look_derived_from_a_shell_look_sets_only_options_wallpaper_and_faces() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("looks");
    let sh = root.join("foreign");
    write(
        &sh,
        "look.toml",
        "[look]\nid = \"foreign\"\nname = \"Foreign\"\nversion = \"1.0.0\"\nkind = \"shell\"\n[shell]\ncompat = \"pleamar\"\nentry = \"shell.qml\"\n",
    );
    write(&sh, "shell.qml", "x\n");
    let text = "[look]\nid = \"foreign-mine\"\nname = \"Mine\"\nversion = \"1.0.0\"\nkind = \"derived\"\n[base]\nid = \"foreign\"\nversion = \">=1.0.0\"\n[style]\nwallpaper = \"w.png\"\n";
    let d = root.join("foreign-mine");
    write(&d, "look.toml", text);
    let l = Look::load(&d, Origin::User).unwrap();
    resolve(&l, &finder(root.clone())).unwrap();
    write(&d, "look.toml", &format!("{text}[style.tokens]\nradius_island = 2\n"));
    let l = Look::load(&d, Origin::User).unwrap();
    let r = resolve(&l, &finder(root)).unwrap_err();
    assert!(
        r.why.contains("sets only its options, its wallpaper and its faces"),
        "{}",
        r.why
    );
}

#[test]
fn a_file_of_both_is_refused_when_put_together() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("looks");
    panel(&root);
    let d = top(
        &root,
        &TOP.replace("[arrangement]", "[lock]\nface = \"face/lock.scn\"\n[arrangement]"),
    );
    write(&d, "face/lock.scn", "scene Face { }\n");
    let l = Look::load(&d, Origin::User).unwrap();
    let (merged, info) = resolve(&l, &finder(root)).unwrap();
    let e = compose(&l, &merged, &info, &t.path().join("run")).unwrap_err();
    assert!(e.contains("face/lock.scn") && e.contains("apart"), "{e}");
}
