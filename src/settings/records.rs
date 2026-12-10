//! The fields of the entries of a list of records, and how each is typed:
//! a window rule, a frame rule, a named workspace, what a shortcut's action
//! acts on. VictiDE's Settings draws its editors from these, and the
//! settings interface its record pages ([`super::lists`]), so an entry is
//! read and written one way wherever it is changed.

use super::iface::show;

/// How a field of an editor is typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum F {
    /// A pattern or a name: a string.
    Text,
    /// Yes, no, or leave it.
    Tri,
    /// A whole number, or nothing.
    Int,
    /// A number, or nothing.
    Float,
    /// `800x600`.
    Size,
    /// `centre` or `x, y`.
    Position,
    /// One of the layouts, or nothing.
    Layout,
    /// One of the three modes (`set-mode`).
    Mode,
    /// A snap zone, or nothing.
    Snap,
    /// Frame or no frame (always written).
    Frame,
    /// A workspace: a number from 1, or a name.
    Workspace,
}

/// (key, label, kind, explanation).
pub const RULE_MATCH: &[(&str, &str, F, &str)] = &[
    (
        "app_id",
        "App id",
        F::Text,
        "A glob (* any text, ? one character) or /a regular expression/",
    ),
    (
        "title",
        "Title",
        F::Text,
        "Like the app id; both must match when both are given",
    ),
];

pub const RULE_DO: &[(&str, &str, F, &str)] = &[
    ("floating", "Float", F::Tri, "Above the tiled layout, in tiling mode"),
    (
        "size",
        "Size",
        F::Size,
        "Width x height in logical pixels, such as 800x600",
    ),
    (
        "position",
        "Position",
        F::Position,
        "centre, or x, y from the usable area's corner",
    ),
    ("workspace", "Workspace", F::Int, "On its display, counting from 1"),
    ("output", "Display", F::Text, "By connector name, such as DP-1"),
    (
        "column_width",
        "Column width",
        F::Float,
        "A share of the screen, 0.1 to 1",
    ),
    (
        "layout",
        "Layout of its workspace",
        F::Layout,
        "When it is the first window there",
    ),
    ("snap", "Snapped to", F::Snap, "A zone of the screen, for a free window"),
    ("fullscreen", "Full screen", F::Tri, ""),
    ("maximized", "Maximized", F::Tri, ""),
    ("focus", "Takes the focus", F::Tri, "When it opens"),
    ("always_on_top", "Always on top", F::Tri, ""),
    ("all_workspaces", "On every workspace", F::Tri, ""),
    ("opacity", "Opacity", F::Float, "0 (invisible) to 1 (opaque)"),
    (
        "inactive_opacity",
        "Opacity without the focus",
        F::Float,
        "0 to 1, while another window has the focus",
    ),
    ("blur", "Blur behind", F::Float, "0 (none) to 64 pixels"),
    ("corner", "Corner radius", F::Float, "0 (square) to 64 pixels"),
    ("shadow", "Shadow", F::Tri, "As the Effects of Windows draw it"),
    ("dim", "Dim without the focus", F::Float, "0 to 1"),
    ("shader", "Window shader", F::Text, "A WGSL file; empty: none"),
    (
        "override_redirect",
        "Effects on self-placed windows",
        F::Tri,
        "X11 tooltips and menus get none otherwise",
    ),
    (
        "secret",
        "Secret",
        F::Tri,
        "Never in plugins' thumbnails or screen colours",
    ),
];

pub const FRAME_FIELDS: &[(&str, &str, F, &str)] = &[
    ("app_id", "App id", F::Text, "A glob or /a regular expression/"),
    ("title", "Title", F::Text, ""),
    (
        "frame",
        "Frame",
        F::Frame,
        "A frame even if the window would draw its own, or none from metator",
    ),
];

pub const WORKSPACE_FIELDS: &[(&str, &str, F, &str)] = &[
    (
        "name",
        "Name",
        F::Text,
        "A word, not a number: shortcuts can show it by name",
    ),
    (
        "output",
        "Display",
        F::Text,
        "By connector name; empty is the first display",
    ),
    ("layout", "Layout", F::Layout, "The layout it starts with"),
];

pub const SNAPS: &[(&str, &str)] = &[
    ("left", "Left half"),
    ("right", "Right half"),
    ("top-left", "Top left quarter"),
    ("top-right", "Top right quarter"),
    ("bottom-left", "Bottom left quarter"),
    ("bottom-right", "Bottom right quarter"),
    ("maximize", "The whole area"),
];

/// What a shortcut's action acts on, where it takes something (victi-config's
/// keys of a binding): a workspace, a column, a monitor, a size, a layout.
pub fn arg_fields(action: &str) -> &'static [(&'static str, &'static str, F, &'static str)] {
    match action {
        "focus-workspace" | "move-window-to-workspace" | "move-column-to-workspace" => &[(
            "workspace",
            "Workspace",
            F::Workspace,
            "Its number on the display, from 1, or a named workspace's name",
        )],
        "move-workspace-to-index" => &[("workspace", "Place", F::Int, "On its display, counting from 1")],
        "focus-column" | "move-column-to-index" => &[("column", "Column", F::Int, "Counting from 1, from the left")],
        "focus-output" | "move-window-to-output" | "move-column-to-output" | "move-workspace-to-output" => {
            &[("output", "Display", F::Text, "By connector name, such as DP-1")]
        }
        "set-column-width" => &[(
            "width",
            "Width",
            F::Text,
            "50% sets it; +10% or -10% changes it (of the usable width)",
        )],
        "set-window-height" => &[(
            "height",
            "Height",
            F::Text,
            "50% sets it; +10% or -10% changes it (of the column)",
        )],
        "set-layout" => &[("layout", "Layout", F::Layout, "Tiling mode with this layout")],
        "set-mode" => &[("mode", "Arrangement", F::Mode, "")],
        _ => &[],
    }
}

/// What a field's empty entry shows as an example ("Such as …"), in the
/// field's own unit and range: a share for an opacity, pixels for a blur
/// or a corner, a number from 1 for a place. Empty: no example.
pub fn example(key: &str, f: F) -> &'static str {
    match (key, f) {
        ("opacity", _) => "0.9",
        ("inactive_opacity", _) => "0.8",
        ("dim", _) => "0.3",
        ("column_width", _) => "0.5",
        ("blur", _) => "16",
        ("corner", _) => "12",
        ("output", _) => "DP-1",
        ("width", _) | ("height", _) => "50%",
        (_, F::Size) => "800x600",
        (_, F::Position) => "centre",
        (_, F::Int | F::Workspace) => "2",
        _ => "",
    }
}

/// A field's text from an entry's value.
pub fn text_of(f: F, v: &toml::Value) -> String {
    match (f, v) {
        (F::Size, toml::Value::Array(a)) if a.len() == 2 => {
            format!("{}x{}", show(&a[0]), show(&a[1]))
        }
        (F::Position, toml::Value::Array(a)) if a.len() == 2 => {
            format!("{}, {}", show(&a[0]), show(&a[1]))
        }
        (F::Tri | F::Frame, toml::Value::Boolean(b)) => b.to_string(),
        (_, v) => show(v),
    }
}

/// A field's text as the value the file takes, or why it cannot be one.
pub fn value_of(f: F, text: &str) -> Result<Option<toml::Value>, String> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let num = |s: &str| {
        s.trim()
            .parse::<i64>()
            .map_err(|_| format!("“{}” is not a whole number", s.trim()))
    };
    Ok(Some(match f {
        F::Text | F::Layout | F::Snap | F::Mode => toml::Value::String(t.to_owned()),
        F::Tri | F::Frame => toml::Value::Boolean(t == "true"),
        F::Int => toml::Value::Integer(num(t)?),
        F::Workspace => match t.parse::<i64>() {
            Ok(n) => toml::Value::Integer(n),
            Err(_) => toml::Value::String(t.to_owned()),
        },
        F::Float => toml::Value::Float(
            t.replace(',', ".")
                .parse::<f64>()
                .map_err(|_| format!("“{t}” is not a number"))?,
        ),
        F::Size => {
            let parts: Vec<&str> = t
                .split(|c: char| c == 'x' || c == '×' || c == ',' || c.is_whitespace())
                .filter(|p| !p.is_empty())
                .collect();
            match parts.as_slice() {
                [w, h] => toml::Value::Array(vec![toml::Value::Integer(num(w)?), toml::Value::Integer(num(h)?)]),
                _ => return Err("a size is width x height, such as 800x600".into()),
            }
        }
        F::Position => {
            if ["centre", "center", "middle"].contains(&t.to_lowercase().as_str()) {
                toml::Value::String("centre".into())
            } else {
                let parts: Vec<&str> = t
                    .split(|c: char| c == ',' || c.is_whitespace())
                    .filter(|p| !p.is_empty())
                    .collect();
                match parts.as_slice() {
                    [x, y] => toml::Value::Array(vec![toml::Value::Integer(num(x)?), toml::Value::Integer(num(y)?)]),
                    _ => return Err("a position is centre, or x, y".into()),
                }
            }
        }
    }))
}
