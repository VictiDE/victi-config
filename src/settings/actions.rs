//! What each binding action is called for a person, and which group of the
//! Shortcuts page it is in. The names are metator.toml's.

/// The groups of the Shortcuts page, in order.
pub const GROUPS: &[&str] = &[
    "Windows",
    "Focus",
    "Columns and layouts",
    "Floating windows",
    "Workspaces",
    "Monitors",
    "Keyboard",
    "Switcher and overview",
    "Shell",
    "Sound and brightness",
    "Screenshots and clipboard",
    "Applications",
    "Plugins",
];

/// The group of a binding, from its table in the file's form: the shell's
/// own commands go with what they do, other commands under Applications.
pub fn group_of(b: &toml::Value) -> &'static str {
    let action = b.get("action").and_then(|a| a.as_str()).unwrap_or("");
    if action != "spawn" {
        return group(action);
    }
    let cmd: Vec<&str> = b
        .get("command")
        .and_then(|c| c.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str()).collect())
        .unwrap_or_default();
    match cmd.as_slice() {
        // The default terminal, with the other programs.
        ["victi-shell", "terminal", ..] => "Applications",
        ["victi-shell", "msg", "osd", ..] | ["victi-shell", "msg", "player", ..] => "Sound and brightness",
        ["victi-shell", "msg", "screenshot" | "clipboard", ..] => "Screenshots and clipboard",
        ["victi-shell", ..] | ["victi-lock", ..] | ["victi-settings", ..] => "Shell",
        _ => "Applications",
    }
}

/// (action, label, group).
pub const ACTIONS: &[(&str, &str, &str)] = &[
    ("close-window", "Close the window", "Windows"),
    ("toggle-maximize", "Maximize or restore", "Windows"),
    ("toggle-fullscreen", "Full screen", "Windows"),
    ("toggle-floating", "Float or tile the window", "Windows"),
    (
        "toggle-mode",
        "Next arrangement: scrolling, tiling, stacking",
        "Windows",
    ),
    ("set-mode", "Switch to an arrangement", "Windows"),
    ("toggle-always-on-top", "Keep above the others", "Windows"),
    ("toggle-on-all-workspaces", "Show on every workspace", "Windows"),
    ("move-to-scratchpad", "Put away in the scratchpad", "Windows"),
    ("toggle-scratchpad", "Bring back the scratchpad", "Windows"),
    ("focus-left", "Focus left", "Focus"),
    ("focus-right", "Focus right", "Focus"),
    ("focus-up", "Focus up", "Focus"),
    ("focus-down", "Focus down", "Focus"),
    ("focus-column-first", "Focus the first column", "Focus"),
    ("focus-column-last", "Focus the last column", "Focus"),
    ("focus-column", "Focus a column by its place", "Focus"),
    (
        "focus-column-right-or-first",
        "Focus right, from the last column to the first",
        "Focus",
    ),
    (
        "focus-column-left-or-last",
        "Focus left, from the first column to the last",
        "Focus",
    ),
    (
        "focus-left-or-output",
        "Focus left, or the monitor on the left",
        "Focus",
    ),
    (
        "focus-right-or-output",
        "Focus right, or the monitor on the right",
        "Focus",
    ),
    ("focus-up-or-output", "Focus up, or the monitor above", "Focus"),
    ("focus-down-or-output", "Focus down, or the monitor below", "Focus"),
    ("focus-up-or-workspace", "Focus up, or the workspace above", "Focus"),
    ("focus-down-or-workspace", "Focus down, or the workspace below", "Focus"),
    ("focus-down-or-left", "Focus down, or left", "Focus"),
    ("focus-down-or-right", "Focus down, or right", "Focus"),
    ("focus-up-or-left", "Focus up, or left", "Focus"),
    ("focus-up-or-right", "Focus up, or right", "Focus"),
    ("focus-down-or-top", "Focus down, from the bottom to the top", "Focus"),
    ("focus-up-or-bottom", "Focus up, from the top to the bottom", "Focus"),
    ("focus-window-top", "Focus the top window of the column", "Focus"),
    ("focus-window-bottom", "Focus the bottom window of the column", "Focus"),
    ("focus-window-previous", "Focus the window before", "Focus"),
    ("move-column-left", "Move the column left", "Columns and layouts"),
    ("move-column-right", "Move the column right", "Columns and layouts"),
    (
        "consume-into-column-left",
        "Join the column on the left",
        "Columns and layouts",
    ),
    (
        "consume-into-column-right",
        "Join the column on the right",
        "Columns and layouts",
    ),
    ("expel-from-column", "Take out of the column", "Columns and layouts"),
    ("grow-column", "Widen the column", "Columns and layouts"),
    ("shrink-column", "Narrow the column", "Columns and layouts"),
    ("cycle-column-width", "Next column width", "Columns and layouts"),
    (
        "cycle-column-width-back",
        "Previous column width",
        "Columns and layouts",
    ),
    ("toggle-tabbed-column", "Column as tabs", "Columns and layouts"),
    ("centre-column", "Centre the column", "Columns and layouts"),
    ("next-layout", "Next tiling layout", "Columns and layouts"),
    ("previous-layout", "Previous tiling layout", "Columns and layouts"),
    ("set-layout", "Tile with a layout", "Columns and layouts"),
    ("swap-left", "Swap with the window on the left", "Columns and layouts"),
    ("swap-right", "Swap with the window on the right", "Columns and layouts"),
    ("swap-up", "Swap with the window above", "Columns and layouts"),
    ("swap-down", "Swap with the window below", "Columns and layouts"),
    ("increase-masters", "One more master window", "Columns and layouts"),
    ("decrease-masters", "One fewer master window", "Columns and layouts"),
    ("rotate-layout", "Turn the layout", "Columns and layouts"),
    (
        "move-column-to-first",
        "Move the column to the start",
        "Columns and layouts",
    ),
    (
        "move-column-to-last",
        "Move the column to the end",
        "Columns and layouts",
    ),
    (
        "move-column-to-index",
        "Move the column to a place",
        "Columns and layouts",
    ),
    (
        "move-column-left-or-to-output-left",
        "Move the column left, or to the left monitor",
        "Columns and layouts",
    ),
    (
        "move-column-right-or-to-output-right",
        "Move the column right, or to the right monitor",
        "Columns and layouts",
    ),
    (
        "consume-or-expel-left",
        "Join the column on the left, or leave it",
        "Columns and layouts",
    ),
    (
        "consume-or-expel-right",
        "Join the column on the right, or leave it",
        "Columns and layouts",
    ),
    (
        "centre-visible-columns",
        "Centre the columns in view",
        "Columns and layouts",
    ),
    (
        "expand-column-to-available-width",
        "Widen the column to fill the free space",
        "Columns and layouts",
    ),
    ("set-column-width", "Set the column's width", "Columns and layouts"),
    ("set-window-height", "Set the window's height", "Columns and layouts"),
    (
        "reset-window-height",
        "Even out the window heights in the column",
        "Columns and layouts",
    ),
    ("snap-left", "Snap left", "Floating windows"),
    ("snap-right", "Snap right", "Floating windows"),
    ("snap-up", "Snap up", "Floating windows"),
    ("snap-down", "Snap down", "Floating windows"),
    ("move-window-to-floating", "Float the window", "Floating windows"),
    ("move-window-to-tiling", "Tile the window", "Floating windows"),
    ("focus-floating", "Focus the floating windows", "Floating windows"),
    ("focus-tiling", "Focus the tiled windows", "Floating windows"),
    (
        "switch-focus-floating-tiling",
        "Focus floating or tiled windows, in turn",
        "Floating windows",
    ),
    ("switch-workspace-up", "Workspace above", "Workspaces"),
    ("switch-workspace-down", "Workspace below", "Workspaces"),
    (
        "move-window-to-workspace-up",
        "Move the window up a workspace",
        "Workspaces",
    ),
    (
        "move-window-to-workspace-down",
        "Move the window down a workspace",
        "Workspaces",
    ),
    (
        "move-column-to-workspace-up",
        "Move the column up a workspace",
        "Workspaces",
    ),
    (
        "move-column-to-workspace-down",
        "Move the column down a workspace",
        "Workspaces",
    ),
    ("focus-workspace", "Show a workspace", "Workspaces"),
    ("focus-workspace-previous", "Back to the last workspace", "Workspaces"),
    (
        "move-window-to-workspace",
        "Move the window to a workspace",
        "Workspaces",
    ),
    (
        "move-column-to-workspace",
        "Move the column to a workspace",
        "Workspaces",
    ),
    (
        "move-window-up-or-to-workspace-up",
        "Move the window up, or to the workspace above",
        "Workspaces",
    ),
    (
        "move-window-down-or-to-workspace-down",
        "Move the window down, or to the workspace below",
        "Workspaces",
    ),
    ("move-workspace-up", "Move the workspace up", "Workspaces"),
    ("move-workspace-down", "Move the workspace down", "Workspaces"),
    ("move-workspace-to-index", "Move the workspace to a place", "Workspaces"),
    ("focus-output-left", "Focus the monitor on the left", "Monitors"),
    ("focus-output-right", "Focus the monitor on the right", "Monitors"),
    (
        "move-window-to-output-left",
        "Move the window to the left monitor",
        "Monitors",
    ),
    (
        "move-window-to-output-right",
        "Move the window to the right monitor",
        "Monitors",
    ),
    (
        "move-column-to-output-left",
        "Move the column to the left monitor",
        "Monitors",
    ),
    (
        "move-column-to-output-right",
        "Move the column to the right monitor",
        "Monitors",
    ),
    (
        "move-workspace-to-output-left",
        "Move the workspace to the left monitor",
        "Monitors",
    ),
    (
        "move-workspace-to-output-right",
        "Move the workspace to the right monitor",
        "Monitors",
    ),
    ("focus-output-up", "Focus the monitor above", "Monitors"),
    ("focus-output-down", "Focus the monitor below", "Monitors"),
    ("focus-output-next", "Focus the next monitor", "Monitors"),
    ("focus-output-previous", "Focus the previous monitor", "Monitors"),
    ("focus-output", "Focus a monitor by its name", "Monitors"),
    (
        "move-window-to-output-up",
        "Move the window to the monitor above",
        "Monitors",
    ),
    (
        "move-window-to-output-down",
        "Move the window to the monitor below",
        "Monitors",
    ),
    (
        "move-window-to-output-next",
        "Move the window to the next monitor",
        "Monitors",
    ),
    (
        "move-window-to-output-previous",
        "Move the window to the previous monitor",
        "Monitors",
    ),
    ("move-window-to-output", "Move the window to a monitor", "Monitors"),
    (
        "move-column-to-output-up",
        "Move the column to the monitor above",
        "Monitors",
    ),
    (
        "move-column-to-output-down",
        "Move the column to the monitor below",
        "Monitors",
    ),
    (
        "move-column-to-output-next",
        "Move the column to the next monitor",
        "Monitors",
    ),
    (
        "move-column-to-output-previous",
        "Move the column to the previous monitor",
        "Monitors",
    ),
    ("move-column-to-output", "Move the column to a monitor", "Monitors"),
    (
        "move-workspace-to-output-up",
        "Move the workspace to the monitor above",
        "Monitors",
    ),
    (
        "move-workspace-to-output-down",
        "Move the workspace to the monitor below",
        "Monitors",
    ),
    (
        "move-workspace-to-output-next",
        "Move the workspace to the next monitor",
        "Monitors",
    ),
    (
        "move-workspace-to-output-previous",
        "Move the workspace to the previous monitor",
        "Monitors",
    ),
    (
        "move-workspace-to-output",
        "Move the workspace to a monitor",
        "Monitors",
    ),
    ("switch-layout", "Next keyboard layout", "Keyboard"),
    (
        "toggle-keyboard-shortcuts-inhibit",
        "Take the keys back from a window, or give them again",
        "Keyboard",
    ),
    ("switcher-next", "Switch windows", "Switcher and overview"),
    ("switcher-previous", "Switch windows backwards", "Switcher and overview"),
    ("toggle-overview", "Overview", "Switcher and overview"),
    ("spawn", "Run a command", "Applications"),
];

/// The label of a binding, from its table in the file's form
/// (`action`, and `workspace`, `layout`, `command`, `keyboard_layout` where
/// they apply). `layouts` names the keyboard layouts in limen.toml's order,
/// for a `switch-layout` to one of them.
pub fn label_in(b: &toml::Value, layouts: &[String]) -> String {
    if b.get("action").and_then(|a| a.as_str()) == Some("switch-layout") {
        return switch_label(switch_target(b), layouts);
    }
    label(b)
}

/// Where a `switch-layout` binding goes: `None` the next layout, else the
/// layout's number from 0.
pub fn switch_target(b: &toml::Value) -> Option<u32> {
    b.get("keyboard_layout")
        .and_then(|v| v.as_integer())
        .and_then(|n| u32::try_from(n).ok())
}

/// What a layout switch is called: "Next keyboard layout", "Switch to
/// German", and for a number past the layouts there are, which one it was.
pub fn switch_label(to: Option<u32>, layouts: &[String]) -> String {
    match to {
        None => "Next keyboard layout".into(),
        Some(n) => match layouts.get(n as usize) {
            Some(name) => format!("Switch to {name}"),
            None => format!("Switch to keyboard layout {} (not set)", n + 1),
        },
    }
}

/// The label of a binding without the keyboard layouts' names (see
/// [`label_in`]).
pub fn label(b: &toml::Value) -> String {
    let action = b.get("action").and_then(|a| a.as_str()).unwrap_or("");
    match action {
        "switch-layout" => switch_label(switch_target(b), &[]),
        "focus-workspace" => match b.get("workspace") {
            Some(toml::Value::Integer(n)) => format!("Show workspace {n}"),
            Some(toml::Value::String(s)) => format!("Show workspace “{s}”"),
            _ => "Show a workspace".into(),
        },
        "move-window-to-workspace" | "move-column-to-workspace" => {
            let what = if action == "move-window-to-workspace" {
                "window"
            } else {
                "column"
            };
            match b.get("workspace") {
                Some(toml::Value::Integer(n)) => format!("Move the {what} to workspace {n}"),
                Some(toml::Value::String(s)) => format!("Move the {what} to workspace “{s}”"),
                _ => table_label(action),
            }
        }
        "move-workspace-to-index" => match b.get("workspace").and_then(toml::Value::as_integer) {
            Some(n) => format!("Move the workspace to place {n}"),
            None => table_label(action),
        },
        "focus-column" => match b.get("column").and_then(toml::Value::as_integer) {
            Some(n) => format!("Focus column {n}"),
            None => table_label(action),
        },
        "move-column-to-index" => match b.get("column").and_then(toml::Value::as_integer) {
            Some(n) => format!("Move the column to place {n}"),
            None => table_label(action),
        },
        "focus-output" | "move-window-to-output" | "move-column-to-output" | "move-workspace-to-output" => {
            match b.get("output").and_then(toml::Value::as_str) {
                Some(o) if action == "focus-output" => format!("Focus the monitor {o}"),
                Some(o) => format!("{} to {o}", table_label(action).trim_end_matches(" to a monitor")),
                None => table_label(action),
            }
        }
        "set-column-width" | "set-window-height" => {
            let size = b.get(if action == "set-column-width" {
                "width"
            } else {
                "height"
            });
            match (action, size.and_then(toml::Value::as_str)) {
                (_, None) => table_label(action),
                ("set-column-width", Some(v)) => {
                    size_label(v, "Column width", "Widen the column by", "Narrow the column by")
                }
                (_, Some(v)) => size_label(
                    v,
                    "Window height",
                    "Make the window taller by",
                    "Make the window shorter by",
                ),
            }
        }
        "set-layout" => {
            let l = b.get("layout").and_then(|l| l.as_str()).unwrap_or("");
            if l == "columns" {
                return "Scrolling arrangement".into();
            }
            let name = super::catalog::LAYOUTS
                .iter()
                .find(|(k, _)| *k == l)
                .map_or(l, |(_, n)| n);
            format!("Tile with {}", name.to_lowercase())
        }
        "set-mode" => {
            let m = b.get("mode").and_then(|l| l.as_str()).unwrap_or("");
            match super::catalog::MODES.iter().find(|(k, _, _)| *k == m) {
                Some((_, name, _)) => format!("{name} arrangement"),
                None => "Switch to an arrangement".into(),
            }
        }
        "spawn" => {
            let cmd: Vec<String> = b
                .get("command")
                .and_then(|c| c.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect())
                .unwrap_or_default();
            spawn_label(&cmd)
        }
        other => table_label(other),
    }
}

/// An action's label in the table (its name in words if it is not there).
fn table_label(action: &str) -> String {
    ACTIONS
        .iter()
        .find(|(n, _, _)| *n == action)
        .map_or_else(|| action.replace('-', " "), |(_, l, _)| (*l).to_owned())
}

/// A width or a height as `set-column-width` and `set-window-height` take
/// it: `"50%"` sets it, `"+10%"` and `"-10%"` change it.
fn size_label(v: &str, set: &str, more: &str, less: &str) -> String {
    match v.trim().as_bytes().first() {
        Some(b'+') => format!("{more} {}", &v.trim()[1..]),
        Some(b'-') => format!("{less} {}", &v.trim()[1..]),
        _ => format!("{set} {}", v.trim()),
    }
}

/// What a command shortcut is called: the shell's own commands by what
/// they do, the rest by the command.
pub fn spawn_label(cmd: &[String]) -> String {
    let words: Vec<&str> = cmd.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["victi-shell", "terminal"] => "Open the terminal".into(),
        ["victi-shell", "terminal", ..] => format!(
            "Run {} in the terminal",
            super::words::join_words(&cmd[2..].iter().filter(|w| *w != "--").cloned().collect::<Vec<_>>())
        ),
        ["victi-shell", "msg", "launcher", ..] => "Open the launcher".into(),
        ["victi-shell", "msg", "notifications", ..] => "Open the notification centre".into(),
        ["victi-shell", "msg", "bar", ..] => "Focus the bar".into(),
        ["victi-shell", "msg", "osd", "volume", "up"] => "Volume up".into(),
        ["victi-shell", "msg", "osd", "volume", "down"] => "Volume down".into(),
        ["victi-shell", "msg", "osd", "volume", "mute"] => "Mute the sound".into(),
        ["victi-shell", "msg", "osd", "mic", "mute"] => "Mute the microphone".into(),
        ["victi-shell", "msg", "osd", "brightness", "up"] => "Brighter".into(),
        ["victi-shell", "msg", "osd", "brightness", "down"] => "Dimmer".into(),
        ["victi-shell", "msg", "screenshot", "region"] => "Screenshot of an area".into(),
        ["victi-shell", "msg", "screenshot", "output"] => "Screenshot of the display".into(),
        ["victi-shell", "msg", "screenshot", "window"] => "Screenshot of a window".into(),
        ["victi-shell", "msg", "screenshot", ..] => "Screenshot".into(),
        ["victi-shell", "msg", "session", ..] => "The session menu".into(),
        ["victi-shell", "msg", "clipboard", ..] => "Clipboard history".into(),
        ["victi-shell", "msg", "player", ..] => "The player".into(),
        ["victi-lock", ..] => "Lock the screen".into(),
        ["victi-settings", ..] => "Open Settings".into(),
        [] => "Run a command".into(),
        _ => format!("Run {}", super::words::join_words(cmd)),
    }
}

pub fn group(action: &str) -> &'static str {
    ACTIONS
        .iter()
        .find(|(n, _, _)| *n == action)
        .map_or("Windows", |(_, _, g)| g)
}

/// Whether the label is known (tests: every default action has one).
/// Whether the action has a name here.
pub fn known(action: &str) -> bool {
    ACTIONS.iter().any(|(n, _, _)| *n == action)
}
