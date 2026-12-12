# victi-config architecture

## Role

One place defines what can be configured, what the defaults are and how a file from an older version is read. Every part of VictiDE depends on this crate rather than parsing TOML itself, so a person editing a file and the future settings program change the same thing, and a wrong value is reported the same way everywhere.

## Files

All under `~/.config/victi/`. A missing file means defaults.

| File | Read by | Holds |
|---|---|---|
| `victi.toml` | everything | appearance shared by all parts: light or dark, accent colour, font, font size, reduced motion, high contrast |
| `limen.toml` | `limen` | input devices and keyboard layouts, outputs (mode, scale, position, VRR), cursor, motion, renderer, Xwayland |
| `metator.toml` | `metator` | key and pointer bindings, layout parameters, focus options, window rules, window frames, the starting mode |
| `shell.toml` | `victi-shell` | bar contents, notification behaviour, launcher, dock, screen lock, wallpaper, on-screen display, session menu, screenshots, clipboard history, the player, how the scenes run, extra components |

## Layout

```
victi-config/
  Cargo.toml
  src/
    lib.rs
    schema/
      shared.rs  limen.rs  metator.rs  rules.rs  frames.rs  shell.rs  features.rs
    load.rs            read, validate, layer over defaults
    watch.rs           file changes -> a new validated value, or an error
    xdg/               the freedesktop files: applications, mimeapps.list,
                       xdg-terminals.list, Exec lines
    migrate.rs         one step per schema version
    error.rs           file, line, what was expected
    bin/victi-config.rs   `check`, `defaults` (later: `migrate`, `schema`)
  defaults/            the shipped default files, with comments (written by hand;
                       a test checks that each equals the defaults in code)
  tests/
    files/             good and bad examples, old versions
```

## Rules

- **Defaults are complete.** Every key has a default in code; the files in `defaults/` are written by hand, a test checks that each loads and equals the code defaults, and they exist so a person has something to read.
- **A bad value never takes the desktop down.** On an invalid file the parts keep their last good settings, and the error (file, line, expected) is shown to the user.
- **Changes apply live.** `watch` hands each part a whole new validated value; the part compares and applies what differs.
- **Versions.** Each file carries `version = N`. `migrate` rewrites an older file in place, keeping comments where it can, and keeps a backup.
- **The schema is exportable** as JSON Schema, for the settings program and for editors.

## Tests

- Every default file loads and equals the defaults in code.
- Each bad example gives the expected error with the right line.
- Each old-version example migrates to the current one.

## First milestone (done)

`victi.toml` with accent colour and light or dark, `metator.toml` with key bindings, the loader and the watcher. No migrations yet: the version is 1.

## The files as built

Both files start with `version = 1`; every other key is optional. Unknown keys and wrong values are errors with file, line and column.

`victi.toml`:

```toml
version = 1
[appearance]
scheme = "dark"          # "light" | "dark"
accent = "#5b8def"       # "#rrggbb"
font = "Inter"
font_size = 11.0         # points, 6 to 96
reduced_motion = false
high_contrast = false
[theme.palette]          # the window frames' colours, each optional: "#rrggbb"
surface = "#1b1d21"      # also text, border_active, border_inactive, accent, accent2, urgent
```

`[theme.palette]` (`SharedConfig.theme.palette`, a `Palette`) colours metator's window frames: `surface`, `text`, `border_active`, `border_inactive`, `accent`, `accent2`, `urgent`, each `Option<Color>`; one not set takes what `scheme` and `accent` give, so the empty palette (the default) leaves the frames as they were. `Palette::NAMES` lists them, `get`/`set` take a colour by name, and `under` layers a palette pushed at run time (metator's `set-palette`) over the file's, colour by colour.

`metator.toml`:

```toml
version = 1
mode = "scrolling"       # "scrolling" | "tiling" | "stacking": at start, and at once when it changes
[columns]
default_width = 0.5      # fraction of usable width, 0.1 to 1.0
gap = 8.0                # logical pixels
outer_gap = 8.0
[[bindings]]
chord = "Super+Return"   # modifiers (Super, Ctrl, Alt, Shift) + one key
action = "spawn"
command = ["foot"]       # only for spawn
```

Actions: `close-window`, `focus-left|right|up|down`, `move-column-left|right`, `toggle-mode` (scrolling, tiling, stacking, scrolling), `set-mode`, `toggle-floating`, `switch-workspace-up|down`, `consume-into-column-left|right`, `expel-from-column`, `grow-column`, `shrink-column`, `move-window-to-workspace-up|down`, `focus-output-left|right`, `toggle-maximize`, `toggle-fullscreen`, `move-window-to-output-left|right`, `switcher-next`, `switcher-previous`, `toggle-overview`, `focus-workspace`, `spawn`, `toggle-keyboard-shortcuts-inhibit` (default `Super+Shift+Escape`: niri's `Mod+Escape` is the session menu here), and metator's layout, column, snapping, workspace and scratchpad actions (below, "Layouts, stacking and named workspaces in `metator.toml`"). `spawn` takes `command = [...]`, `focus-workspace` takes `workspace = N` (from 1) or `workspace = "name"`, `set-layout` takes `layout = "grid"`, `set-mode` takes `mode = "tiling"`, and `switch-layout` takes `keyboard_layout = "next"` (the default) or `keyboard_layout = N`; no other action takes an argument, and an argument on the wrong action is an error.

Decisions:

- **Bindings are structured tables**, not strings: `chord` and `action` (a name) plus the arguments of that action as further keys. In code, `Action` is an enum whose variants carry their arguments, so new actions and arguments are added without changing the shape.
- **A `[[bindings]]` list in a file replaces the default list** as a whole; it is not merged per chord. A chord may be bound only once.
- **Three switches per binding**, each optional, with a default that depends on the binding (`Binding::new`, `Binding::default_*`), so a file written before they existed gets sensible ones: `repeat` (held down, the action runs again at the keyboard's repeat delay and rate; default true for the volume and backlight keys and for the actions that move or resize one step, the strip's `-or-` forms that go on to an output or workspace at the end, workspaces moved up or down and widths or heights changed by `+N%` or `-N%` included), `allow_when_locked` (works at the lock screen; default true only for `switch-layout` and for programs that only steer the sound, the backlight or the media player: `victi-shell msg osd` volume, microphone and brightness orders and `playerctl` play-pause, play, pause, stop, next, previous; written `true` on anything but `spawn` and `switch-layout` it is an error, since nothing may change the windows of a locked session), and `allow_inhibiting` (a window with a keyboard shortcuts inhibitor, such as a virtual machine, may take the chord; default true except for `victi-lock`, `victi-shell msg session` and `toggle-keyboard-shortcuts-inhibit`, which cannot be given `true`). Written back, a binding carries only the switches that differ from its defaults. The window manager applies `repeat` itself; the other two are for the compositor, which metator tells with each binding (`limen_key_binding_v1.set_switches`, the window-management protocol's fifth revision); limen keeps every key a password could need from a `when_locked` binding.
- Chords are case-insensitive, modifier order does not matter; they are stored in a canonical form (`Super+Shift+Return`). Key names are the xkb keysym names, matched without regard to case, from a closed list: a letter, a digit, `F1` to `F24`, and `Return`, `Escape`, `Tab`, `Space`, `BackSpace`, `Delete`, `Insert`, `Home`, `End`, `Page_Up`, `Page_Down`, `Left`, `Right`, `Up`, `Down`, `Print`, `comma`, `period`, `minus`, `equal`, `plus`, `slash`, `backslash`, `semicolon`, `apostrophe`, `grave`, `bracketleft`, `bracketright`, and the media and system keys `XF86AudioRaiseVolume`, `XF86AudioLowerVolume`, `XF86AudioMute`, `XF86AudioMicMute`, `XF86AudioPlay`, `XF86AudioPause`, `XF86AudioNext`, `XF86AudioPrev`, `XF86AudioMedia`, `XF86MonBrightnessUp` and `XF86MonBrightnessDown`. Any other name is an error that lists these (`Chord::key_names()` gives the list, for a settings editor). The names live in one table in `schema/metator.rs`, which the parser validates against and which also gives each key its xkb keysym as a plain number (the values are those of `xkbcommon-keysyms.h`; a test checks them): `Chord::keysym()` (letters are their lower-case code point, `Return` is 0xff0d, `F1` is 0xffbe, and so on). `Modifiers` has `has_super`, `has_ctrl`, `has_alt` and `has_shift`. Consumers map these to their own protocol (masks, bitfields) and do not keep key tables of their own; there is no dependency on xkbcommon.
- The watcher watches the directory (so rename-into-place saves are seen), creates it if missing, reads after 100 ms of quiet, and delivers `Updated` only when the value changed or the file became valid again after an error. The first event after start is the initial state.
- Older versions are migrated in memory when read; rewriting files on disk (`migrate` subcommand, backups) is not built yet.

## Window rules, pointer bindings and focus in `metator.toml`

Same file, same rules as above: keys are snake_case (`follows_mouse`, `app_id`), values kebab-case. `MetatorConfig` has `focus`, `pointer_bindings` and `rules` next to `bindings`.

```toml
[focus]
follows_mouse = false            # focus the window under the pointer (no raise)
on_activation = "smart"          # "focus" | "smart" | "urgent"

[[pointer_bindings]]             # a list in the file replaces the defaults
chord = "Super+MouseLeft"        # modifiers + MouseLeft|MouseRight|MouseMiddle|MouseBack|MouseForward
action = "move-window"           # "move-window" | "resize-window"

[[rules]]                        # every matching rule applies, in order; later ones override
app_id = "org.gnome.*"           # glob, or /regex/
title = "/Preferences$/"
floating = true
size = [800, 600]
position = "centre"              # or [x, y]
workspace = 2
output = "DP-1"
column_width = 0.33
fullscreen = false
maximized = false
focus = true
opacity = 0.95
```

| Key | Values | Default |
|---|---|---|
| `[focus]` `follows_mouse` | bool | false |
| `on_activation` | `"focus"` (always focus, show the workspace), `"smart"` (focus on the shown workspace of the focused output, else urgent), `"urgent"` (only mark) | `"smart"` |
| `[[pointer_bindings]]` `chord` | modifiers (`Super`, `Ctrl`, `Alt`, `Shift`, each once) joined with `+`, then one button; case-insensitive, stored as `Super+Shift+MouseLeft` | |
| `action` | `"move-window"`, `"resize-window"` | |
| `[[rules]]` `app_id`, `title` | pattern (below); at least one is required | |
| `floating`, `fullscreen`, `maximized`, `focus` | bool | unset: leave alone |
| `size` | `[width, height]`, each at least 1 | unset |
| `position` | `"centre"` (`"center"` is accepted too) or `[x, y]` from the usable area's top-left corner | unset |
| `workspace` | from 1; past the last one the window goes to the empty workspace at the end | unset |
| `output` | connector name, not empty | unset |
| `column_width` | 0.1 to 1 | unset |
| `opacity` | 0 to 1 | unset |

- **Pointer bindings** default to `Super+MouseLeft` = `move-window` and `Super+MouseRight` = `resize-window`. A list replaces the defaults entirely; `pointer_bindings = []` means no pointer bindings. A chord may be bound once; modifier order and case do not matter, so `shift+super+mouseleft` and `Super+Shift+MouseLeft` are the same chord. `PointerChord` is typed like `Chord`: `modifiers` and a `PointerButton`, whose `code()` is the Linux input event code (`BTN_LEFT` 0x110, `BTN_RIGHT` 0x111, `BTN_MIDDLE` 0x112, `MouseBack` = `BTN_SIDE` 0x113, `MouseForward` = `BTN_EXTRA` 0x114), so consumers keep no button table. A pointer chord with no modifier is allowed.
- **Patterns.** `/.../` is a regular expression matched anywhere in the value unless anchored; anything else is a glob over the whole value, where `*` is any run of characters, `?` any one character and everything else itself. A single `/` or `/usr/bin` is a glob. A glob has no malformed form. The matched value is the window's app id or title, empty when the window has none.
- **Regular expressions are not compiled by this crate.** `regex` is not a dependency of victi-config, which so far keeps its dependencies to serde, toml and notify, and whether an expression is valid depends on the regex crate's enabled features (metator turns off Unicode tables that a default build has), so only the consumer can say. This crate checks that the delimiters are there, that the expression is not empty (`//`) and that it does not end in a lone backslash; the program that applies the rules compiles the expression and reports what is left. `Pattern::Regex` holds the expression without its slashes.
- **A rule needs a matcher.** A `[[rules]]` entry with neither `app_id` nor `title` is an error at its header; write `app_id = "*"` to match every window. A rule with matchers and nothing to do is allowed. Rules apply once, when the window opens; all matching rules apply in the order written and a later one overrides what an earlier one set (the consumer does the merge, `rules` is the list as written).
- **Errors** carry the file, line and column of the value, like everywhere else; a duplicated pointer chord is reported at the second one, a rule without a matcher at its `[[rules]]` line.
- **Default key bindings** for the actions added with these tables: `Super+M` toggle-maximize, `Super+Shift+F` toggle-fullscreen, `Super+Ctrl+Shift+Left|Right` move-window-to-output-left|right (next to `Super+Ctrl+Left|Right` for focus-output), `Super+1` to `Super+9` focus-workspace 1 to 9.
- **Default bindings for the shell and the lock** (`spawn`, the programs found on the PATH metator was started with, which the session sets to its own first): `Super+D` `victi-shell msg launcher toggle`, `Super+L` `victi-lock`, `Super+N` `victi-shell msg notifications centre`, `Super+B` `victi-shell msg bar focus`. A `[[bindings]]` list in a file replaces them with the rest.
- **Default bindings for the shell's features** (`spawn`, as above): `XF86AudioRaiseVolume`, `XF86AudioLowerVolume`, `XF86AudioMute` `victi-shell msg osd volume up|down|mute`; `XF86AudioMicMute` `osd mic mute`; `XF86MonBrightnessUp`, `XF86MonBrightnessDown` `osd brightness up|down`; `Print` and `Super+Shift+S` `screenshot region`; `Shift+Print` `screenshot output`; `Super+Shift+W` `screenshot window`; `Super+Escape` `session` (the session menu); `Super+V` `clipboard` (the clipboard history); `Super+Alt+M` and `XF86AudioMedia` (the media key, keysym `0x1008ff32`) `player toggle` (the full-screen player). Every chord was free: none of the earlier defaults moved.

## Hot corners in `metator.toml`

`[hot_corners]` (`HotCornersConfig`, `src/schema/corners.rs`): the pointer resting in a corner of a monitor runs an action. No corner is configured by default (the feature is offered, not a default action); `defaults/metator.toml` shows two, commented.

```toml
[hot_corners]
enabled = true                   # every corner on or off; the list is kept
size = 3                         # the corner's square, logical pixels, 1 to 64
delay = 200                      # ms the pointer rests first, 0 to 5000

[[hot_corners.corner]]
corner = "top-left"              # "top-left" | "top-right" | "bottom-left" | "bottom-right"
on_output = "DP-1"               # only that monitor's corner; every monitor's when left out
action = "toggle-overview"       # any [[bindings]] action, with its arguments
delay = 300                      # its own delay
in_fullscreen = false            # also over a fullscreen window (default false)
inner = false                    # also where another monitor continues past the corner (default false)
```

- **The action is a binding's**: `action` and its arguments (`command` for `spawn`, `workspace`, `column`, `output`, `width`, `height`, `layout`, `keyboard_layout`) are read by the bindings' own parser (`metator::action_of`, shared by `[[bindings]]` and `[[hot_corners.corner]]`), with the same messages, each beginning `corner "top-left"` (and `of DP-1` for one output) and said at the entry's `corner = ...` line. So the selector of the monitor is `on_output`, not `output`, which is the argument of `focus-output` and the `move-...-to-output` actions.
- Two entries for the same corner of the same monitor (or both of every monitor) are an error at the second one's header; the same corner of one monitor and of all is not (the monitor's own entry wins in metator).
- `HotCornersConfig::delay_of` gives an entry's delay. `corner_name` gives the file's name of a `Corner` (the same enum as the notifications' corner).
- What metator does with them (when a corner runs, the corners two monitors share, how the pointer reaches it without waking metator on every motion) is in metator's `docs/architecture.md`, "Hot corners".

## The overview in `metator.toml`

`[overview]` (`OverviewConfig`, `src/schema/overview.rs`): the overview `toggle-overview` opens, in which every workspace of each monitor is drawn zoomed out, stacked from top to bottom over the monitor's wallpaper (metator's `docs/architecture.md`, "The overview").

```toml
[overview]
zoom = 0.5                 # a workspace's size, a part of the monitor's, 0.2 to 0.8
wallpaper = true           # the wallpaper behind the workspaces; false: a plain fill
backdrop = "look"          # "look": the look's dim and blur (ov_backdrop_dim, ov_backdrop_blur); "own": below
backdrop_dim = 30          # with "own": percent darker, 0 to 90 (0 leaves the wallpaper)
backdrop_blur = 16         # with "own": blur in logical pixels, 0 to 64 (0 leaves it sharp)
hot_corner = "top-left"    # "top-left" | "top-right" | "bottom-left" | "bottom-right" | "none"
gesture_fingers = "four"   # "four" | "three" | "off": the touchpad swipe up that opens it
```

- **The hot corner** is an entry of `[hot_corners]` with `toggle-overview` that metator adds for every monitor (`[hot_corners] enabled`, `size` and `delay` apply to it as to the others); an entry of the person's own for the same corner (of every monitor, or of one) takes its place there.
- **The swipe**: with `"three"` a vertical three-finger swipe opens and closes the overview instead of switching workspaces (across, three fingers still scroll the strip).
- **The backdrop**: a look sets its dim and blur as tokens of `lib/tokens.scn`; `backdrop = "own"` puts the person's values in their place. Both 0 is the wallpaper as the desktop shows it.
- Settings shows the seven keys in Windows, "Overview" (catalogue ids `overview_*`).

## Layouts, stacking and named workspaces in `metator.toml`

Same file, same rules: snake_case keys, kebab-case values, `deny_unknown_fields`, errors with file, line and column. Everything has a default, so a file without these tables is metator as it was; `defaults/metator.toml` has them all, commented.

### Three modes, and files from before

`mode` is one of three, for every workspace at once: `"scrolling"` (scrolling columns, `[columns]`: the default), `"tiling"` (the layouts of `[layout]`: master and stack, monocle, grid, spiral, dwindle, scripted ones) and `"stacking"` (free windows, `[stacking]`). `toggle-mode` goes from one to the next in that order, `set-mode` (`mode = "..."`) to one. `Mode` has `ALL`, `name()`, `next()` and `Display`.

Until 2026-12-01 there were two modes, and scrolling columns were tiling mode's first (and default) layout. Version 1 files keep the meaning they had (`MetatorConfig::resolve`, run by the loader before the checks; each reading leaves a line in `MetatorConfig::notices`, which metator logs and `victi-config check` prints as `note:`):

| The file says | It means |
|---|---|
| `mode = "tiling"`, `[layout] default = "columns"` or no `default` (the defaults of 0.1.0 to 0.2.4, and every file Settings wrote from them) | scrolling; tiling layout `master-stack` |
| `mode = "tiling"`, `[layout] default = "grid"` (any tiling layout) | tiling with grid |
| no `mode`, `[layout] default = "grid"` | tiling with grid (tiling was the default mode) |
| no `mode`, no `default` or `"columns"` | scrolling |
| `mode = "stacking"`, any `default` | stacking (`"columns"`: tiling layout `master-stack`) |
| `mode = "scrolling"` | scrolling |
| `"columns"` in `cycle` | left out (one notice); a cycle of `"columns"` alone becomes the default layout alone |
| `layout = "columns"` in `[[rules]]`, `[[workspaces]]`, `set-layout` | kept: metator reads it (a rule or workspace: no tiling layout of its own; `set-layout columns`: scrolling mode) |

So a file that wants tiling mode says `mode = "tiling"` and a tiling layout in `[layout] default` (the defaults file has `default = "master-stack"` written out). A schema version 2 with a migration would have said it more plainly, but every file would have had to change version, and older programs would then reject them all; the readings above cost nothing to files that already say what they mean.

```toml
[layout]
default = "master-stack"         # tiling mode: the layout new workspaces get
cycle = ["master-stack", "monocle", "grid", "spiral", "dwindle"]   # next-layout / previous-layout, in tiling mode

[layout.master_stack]
ratio = 0.55                     # 0.1 to 0.9
masters = 1                      # 0 to 64
orientation = "left"             # "left" | "top" | "right" | "bottom"

[layout.spiral]                  # spiral and dwindle
ratio = 0.5                      # 0.1 to 0.9

[layout.struts]                  # room kept free at each side of every output, px, 0 to 2048
left = 0
top = 0
right = 0
bottom = 0

[fixed_workspaces]               # not [workspaces]: that name is the [[workspaces]] list
count = 0                        # 0: dynamic workspaces; 1 to 99: that many, numbered across the outputs

[columns]                        # beside default_width, gap, outer_gap
centre = "never"                 # "never" | "always" | "on-overflow"
centre_single = false            # a lone column in the middle, whatever centre says
presets = [0.3333333333333333, 0.5, 0.6666666666666666, 1.0]   # cycle-column-width

[stacking]
snap = true                      # snapping by dragging against an output's edge
snap_edge = 8                    # how near the pointer must be, px, 0 to 256
snap_corner = 0.25               # the part of a side edge's height that makes a quarter, 0 to 0.5
magnet = 12                      # magnetic edges, px, 0 to 256; 0: off
remember = true                  # sizes and places per app id
state_file = ""                  # where to keep them between runs; empty: in memory only

[[workspaces]]                   # named workspaces, in this order, topmost first
name = "web"
output = "DP-1"                  # optional
layout = "monocle"               # optional

[[rules]]                        # four more keys on the rules above
layout = "monocle"
always_on_top = true
all_workspaces = true
snap = "left"                    # "left" | "right" | "top-left" | "top-right" | "bottom-left" | "bottom-right" | "maximize"
```

| Key | Values | Default |
|---|---|---|
| `mode` | `"scrolling"`, `"tiling"`, `"stacking"` (older files: above) | `"scrolling"` |
| `[layout]` `default` | `LayoutKind`: `"master-stack"`, `"monocle"`, `"grid"`, `"spiral"`, `"dwindle"` (`"columns"`: above) | `"master-stack"` |
| `cycle` | a list of tiling layouts: at least one, none twice, the order is kept (`"columns"` is left out) | all five, in the order above |
| `[layout.master_stack]` `ratio` | 0.1 to 0.9 (the range the layouts keep a ratio in) | 0.55 |
| `masters` | 0 to 64 (`increase-masters` stops at 64 too) | 1 |
| `orientation` | `"left"`, `"top"`, `"right"`, `"bottom"` | `"left"` |
| `[layout.spiral]` `ratio` | 0.1 to 0.9 | 0.5 |
| `[layout.struts]` `left`, `top`, `right`, `bottom` | 0 to 2048 logical pixels (`MAX_STRUT`), kept free on every output in every mode, beside layer surfaces' exclusive zones; metator's `set-struts` adds a shell's own at run time | 0 |
| `[fixed_workspaces]` `count` | 0 to 99 (`MAX_FIXED_WORKSPACES`). 0: dynamic workspaces (each output its own, one empty at the end, empty ones go when left). N: exactly N workspaces numbered 1 to N across all outputs, Hyprland's way (each on one output; a new output takes the lowest-numbered empty one no output shows; empty ones stay; `focus-workspace N` shows N where it is); named `[[workspaces]]` then name workspaces 1, 2, … in order | 0 |
| `[columns]` `centre` | `"never"`, `"always"`, `"on-overflow"` | `"never"` |
| `centre_single` | bool | false |
| `presets` | 1 to 8 widths, each 0.1 to 1 (as `default_width`), each larger than the one before | a third, a half, two thirds, 1 (written as the numbers `1/3` and `2/3` are in `f64`, so the defaults file is the default in code) |
| `[stacking]` `snap`, `remember` | bool | true |
| `snap_edge` | whole pixels, 0 to 256 | 8 |
| `snap_corner` | 0 to 0.5 (more would make the corners overlap) | 0.25 |
| `magnet` | whole pixels, 0 to 256 | 12 |
| `state_file` | a path, a leading `~/` is `$HOME/`; empty (or only spaces): none | `""` |
| `[[workspaces]]` `name` | not empty, not a number (numbers count workspaces), unique | required |
| `output` | a connector name, not empty | unset: the first output without one |
| `layout` | a layout: its tiling layout (`"columns"`: none of its own) | unset: `[layout] default` |
| `[[rules]]` `layout`, `always_on_top`, `all_workspaces`, `snap` | a layout, bool, bool, a zone | unset: leave alone |

- **Types.** `LayoutKind` (with `ALL`, the six names `set-layout` takes, `TILING`, the five of tiling mode, `is_tiling()`, `name()` and `Display`), `Orientation`, `Centre`, `SnapZone`; `LayoutConfig` (with `MasterStackConfig` and `SpiralConfig`), `StackingConfig` (`state_path()` gives the file as a path, with `~/` expanded) and `WorkspaceConfig`. `MetatorConfig` has `layout`, `stacking` and `workspaces` next to `columns`; `ColumnsConfig` has `centre`, `centre_single` and `presets`; `Rule` has `layout`, `always_on_top`, `all_workspaces` and `snap`. The ranges are the ones metator clamps to; a value outside one is an error here instead of being clamped there.
- **`cycle` does not have to contain `default`**; `next-layout` then goes round the list from wherever the workspace is (in tiling mode; in the others it does nothing). Names of layouts are the six above and nothing else (`LayoutKind` is the closed set the consumer implements).
- **Workspace names** are words: `focus-workspace` takes a number or a name and a name that is a number could never be reached by name, so `name = "2"` is an error (`"2fa"` is fine). A name used twice is reported at the second `name` line. Whether an `output` exists is for metator to find out when outputs appear.
- **Rules** `layout`, `always_on_top`, `all_workspaces` and `snap` apply as the others do, once, when the window opens; what they do is metator's (docs/architecture.md and docs/layouts.md there).

### Actions of metator's own

Every action below is a name for `action = "..."` in `[[bindings]]`, a variant of `Action`, and has the default chord shown (no collision with the other defaults: the duplicate-chord test covers the whole list). `swap-left`, `swap-right`, `move-column-to-output-left` and `-right` have none, `set-layout` and `set-mode` have none because they need an argument, and `switch-layout` has none because xkb options in limen.toml (`grp:alt_shift_toggle`) already switch layouts; `[[bindings]]` can bind them.

| Action | Default chord |
|---|---|
| `next-layout`, `previous-layout` (tiling mode only) | `Super+Shift+Space`, `Super+Ctrl+Space` |
| `set-layout` (`layout = "grid"`: tiling mode with that layout; `"columns"`: scrolling mode) | none |
| `set-mode` (`mode = "scrolling"`, `"tiling"`, `"stacking"`) | none (`toggle-mode` keeps `Super+Space`) |
| `swap-up`, `swap-down` | `Super+Shift+Up`, `Super+Shift+Down` (left and right are `move-column-left` and `-right`, which swap in the list layouts) |
| `swap-left`, `swap-right` | none |
| `increase-masters`, `decrease-masters` | `Super+I`, `Super+Shift+I` |
| `rotate-layout` | `Super+O` |
| `cycle-column-width`, `cycle-column-width-back` | `Super+R`, `Super+Shift+R` |
| `toggle-tabbed-column` | `Super+W` |
| `centre-column` | `Super+C` |
| `move-column-to-workspace-up`, `-down` | `Super+Ctrl+Page_Up`, `Super+Ctrl+Page_Down` |
| `move-column-to-output-left`, `-right` | none |
| `snap-left`, `snap-right`, `snap-up`, `snap-down` | `Super+Alt+Left`, `Right`, `Up`, `Down` |
| `toggle-always-on-top` | `Super+Shift+T` |
| `toggle-on-all-workspaces` | `Super+Shift+A` |
| `move-workspace-to-output-left`, `-right` | `Super+Alt+Shift+Left`, `Super+Alt+Shift+Right` |
| `focus-workspace-previous` | `Super+grave` |
| `move-to-scratchpad`, `toggle-scratchpad` | `Super+Shift+minus`, `Super+S` |
| `focus-workspace` with `workspace = "web"` | none (`Action::FocusWorkspaceNamed`; with a number it is `Action::FocusWorkspace`, as before) |
| `switch-layout` (`keyboard_layout = "next"` or `= N`) | none |

### Actions of the strip, the outputs and floating windows

The verbs niri users expect, in metator's naming. Each is an `action = "..."` name, a variant of `Action` (the same name in CamelCase unless said), and runs from metator's socket too (`action NAME [ARG]`). What each does in the layouts that are not a strip is metator's (its `docs/architecture.md`, "Actions of the strip").

| Action | Argument | Default chord |
|---|---|---|
| `focus-column-first`, `focus-column-last` | | `Super+Home`, `Super+End` |
| `focus-column-right-or-first`, `focus-column-left-or-last` | | none |
| `focus-column` | `column = N`, from 1 | none |
| `focus-left-or-output`, `focus-right-or-output`, `focus-up-or-output`, `focus-down-or-output` | | none |
| `focus-up-or-workspace`, `focus-down-or-workspace` | | none |
| `focus-down-or-left`, `focus-down-or-right`, `focus-up-or-left`, `focus-up-or-right` | | none |
| `focus-down-or-top`, `focus-up-or-bottom`, `focus-window-top`, `focus-window-bottom` | | none |
| `focus-window-previous` | | none |
| `focus-floating`, `focus-tiling` | | none |
| `switch-focus-floating-tiling` | | `Super+Shift+V` |
| `move-window-to-floating`, `move-window-to-tiling` | | none |
| `move-column-to-first`, `move-column-to-last` | | `Super+Ctrl+Home`, `Super+Ctrl+End` |
| `move-column-to-index` (`Action::MoveColumnToIndex`) | `column = N`, from 1 | none |
| `move-window-up-or-to-workspace-up`, `move-window-down-or-to-workspace-down` | | none |
| `move-column-left-or-to-output-left`, `move-column-right-or-to-output-right` | | none |
| `consume-or-expel-left`, `consume-or-expel-right` | | none |
| `centre-visible-columns` | | `Super+Ctrl+C` |
| `expand-column-to-available-width` | | `Super+Ctrl+F` |
| `set-column-width` | `width = "50%"`, `"+10%"`, `"-10%"` (`SizeChange`) | none |
| `set-window-height` | `height = "50%"`, `"+10%"`, `"-10%"` | none |
| `reset-window-height` | | `Super+Ctrl+R` |
| `move-window-to-workspace` | `workspace = N` (`Action::MoveWindowToWorkspace`) or `= "web"` (`MoveWindowToWorkspaceNamed`) | `Super+Shift+1` to `9` |
| `move-column-to-workspace` | the same (`MoveColumnToWorkspace`, `MoveColumnToWorkspaceNamed`) | `Super+Ctrl+1` to `9` |
| `move-workspace-up`, `move-workspace-down` | | none |
| `move-workspace-to-index` | `workspace = N`, from 1 (a number only) | none |
| `focus-output-up`, `-down`, `-next`, `-previous` | | none |
| `move-window-to-output-up`, `-down`, `-next`, `-previous` | | none |
| `move-column-to-output-up`, `-down`, `-next`, `-previous` | | none |
| `move-workspace-to-output-up`, `-down`, `-next`, `-previous` | | none |
| `focus-output`, `move-window-to-output`, `move-column-to-output`, `move-workspace-to-output` | `output = "DP-1"`, a connector name (`Action::FocusOutputNamed` and so on) | none |

- **Arguments** are keys of the binding beside `action`, as `workspace` is for `focus-workspace`: `column` (a whole number from 1), `output` (not empty), `width` and `height` (`SizeChange`: `Set(1..=100)` from `"50%"`, `Adjust(-100..=100, not 0)` from `"+10%"` and `"-10%"`; whole percent, no pixels: columns are fractions of the usable width). A key on an action that does not take it is an error naming the actions that do, as for `workspace`; `move-workspace-to-index` with a name is an error.
- **Default chords** only where the defaults had a free and conventional one: niri's for the strip's ends, the free width, centring the visible columns, resetting heights and switching between floating and tiled windows; i3's and sway's `Super+Shift+N` for a window to workspace N, and `Super+Ctrl+N` for its column (as `Super+Ctrl+Page_Up` moves the column where `Super+Shift+Page_Up` moves the window). The duplicate-chord test covers them with the rest.

`switch-layout` (`Action::SwitchKeyboardLayout { to: KeyboardLayout }`) switches the keyboard's layout, the xkb group of limen.toml's `[input.keyboard] layout` (`"us,de"`), for every client: `keyboard_layout = "next"` (the default when the key is left out) goes to the next one and after the last to the first, `keyboard_layout = N` to layout N, counting from 0 in that list. A negative number or another word is an error, and so is `keyboard_layout` on another action. metator's socket runs it as `action switch-layout next|N`.

`[[bindings]]` replaces the default list as a whole, as before: a file that binds anything loses these chords with the rest of the defaults unless it writes them again.

## Frames in `metator.toml`

Server-side window frames (a border, and a title bar with buttons) that metator draws round a window, and per-window rules that turn them on or off. Same rules as above. `MetatorConfig` has `frames: FramesConfig`; the rules are `frames.rules`, next to the window rules in `rules`.

```toml
[frames]
enabled = true                       # server-side frames at all
tiled = "border"                     # tiled windows: "border" | "title" | "none"
title_height = 32                    # logical pixels, 16 to 96
buttons = ":minimize,maximize,close" # LEFT:RIGHT

[[frames.rules]]                     # every matching rule applies, in order; later ones override
app_id = "org.gnome.*"               # glob, or /regex/, as in [[rules]]
title = "*"
frame = false                        # true: a frame even if the window prefers its own
```

| Key | Values | Default |
|---|---|---|
| `[frames]` `enabled` | bool; false: no window gets a frame, and the rules are not consulted | true |
| `tiled` | what a tiled window's frame shows: `"border"` (the border only), `"title"` (border and title bar), `"none"`; floating windows and every window in stacking mode get border and title bar | `"border"` |
| `title_height` | logical pixels, 16 to 96 | 32 |
| `buttons` | `"LEFT:RIGHT"`, each side a comma list of `close`, `maximize`, `minimize` from left to right | `":minimize,maximize,close"` |
| `[[frames.rules]]` `app_id`, `title` | pattern, as in `[[rules]]`; at least one is required | |
| `frame` | bool, required: true gives a frame even to a window that would rather draw its own decorations, false gives none | |

- **Buttons** are typed: `FrameButtons { left, right }`, two `Vec<FrameButton>` in order from left to right, with `FrameButton::{Close, Maximize, Minimize}` (`name()` is the name in the file, `FrameButton::ALL` the list). Either side may be empty (`"close:"`, `":"` for no buttons); a button may appear once on both sides together; names are lower case; spaces round a name are allowed. A value without `:`, with two, with an unknown name, a repeated one or an empty one (`":close,"`) is an error at the `buttons` line. `FrameButtons` serialises as the canonical string (`"close:minimize,maximize"`, no spaces) and `contains(button)` says whether either side has it.
- **Who gets a frame.** Without a rule, the window's own preference decides (metator frames a window that does not say it would rather draw its own decorations). Every matching `[[frames.rules]]` applies in the order written and the last one decides, so `frame` is required (a rule without it would do nothing). As for `[[rules]]`, the consumer does the matching and the merge (`frames.rules` is the list as written) and compiles the regular expressions; a rule without a matcher is an error at its `[[frames.rules]]` line. `TiledFrame` is the type of `tiled`.
- **The switcher and the overview** are bindable actions that came with the frames: `switcher-next` (`Action::SwitcherNext`) opens the window switcher, or moves its selection on while it is open, and `switcher-previous` (`Action::SwitcherPrevious`) moves it back; metator picks the selected window when the chord's modifiers are released. `toggle-overview` (`Action::ToggleOverview`) shows or leaves the overview of the focused output's windows. None takes an argument. Default bindings: `Alt+Tab` switcher-next, `Alt+Shift+Tab` switcher-previous, `Super+Tab` toggle-overview.

## `limen.toml`

The compositor. Starts with `version = 1`; every key is optional; unknown keys and wrong values are errors with file, line and column. `LimenConfig` holds `input` (`keyboard`, `pointer`, `touchpad`), `outputs`, `cursor`, `motion`, `render` and `xwayland`; `load_dir::<LimenConfig>`, `load_file`, `load_str` and `watch_channel::<LimenConfig>` work as for the other files. The commented default file is `defaults/limen.toml`.

| Key | Values | Default |
|---|---|---|
| `[input.keyboard]` `layout` | xkb layout or comma list, no spaces | `"us"` |
| `variant`, `options`, `model` | xkb strings, no spaces; empty is the xkb default | `""` |
| `repeat_delay` | ms, 100 to 5000 | 600 |
| `repeat_rate` | per second, 1 to 200 | 25 |
| `numlock` | bool | false |
| `[input.pointer]`, `[input.touchpad]` `accel_speed` | -1.0 to 1.0 | 0.0 |
| `accel_profile` | `"adaptive"` or `"flat"` | `"adaptive"` |
| `natural_scroll` | bool | pointer false, touchpad true |
| `left_handed` | bool | false |
| `scroll_factor` | 0.1 to 10 | 1.0 |
| touchpad `tap`, `tap_drag`, `disable_while_typing` | bool | true |
| touchpad `click_method` | `"button_areas"` or `"clickfinger"` | `"button_areas"` |
| touchpad `scroll_method` | `"two_finger"` or `"edge"` | `"two_finger"` |
| `[cursor]` `theme` | xcursor theme name | `"default"` |
| `size` | logical pixels, 8 to 256 | 24 |
| `[motion]` `enabled` | bool | true |
| `spring_stiffness` | 10 to 10000 | 800 (the compositor's own value) |
| `damping_ratio` | 0.1 to 5; 1 is critical | 1.0 |
| `workspace` | `"slide"` (the outgoing workspace's windows move out and the incoming one's in, vertically, in the direction of the switch, with the spring above), `"fade"` (one fades out while the other fades in), `"none"`; drawn by the window manager (metator), `none` whenever `enabled = false` or `reduced_motion` (`WorkspaceMotion::resolve`) | `"slide"` |
| `[motion.shaders]` `open`, `close`, `resize` | a WGSL file (relative to the settings folder, `~/...` or absolute) or WGSL inline (a value with a newline or `{`), at most 64 KiB; `ShadersConfig::source` tells which | unset: the compositor's own animation |
| `open_duration`, `close_duration` | milliseconds, 50 to 5000 | 250, 200 |
| `open_curve`, `close_curve` | `"linear"`, `"ease"`, `"ease-in"`, `"ease-out"`, `"ease-in-out"`, `[x1, y1, x2, y2]` (x within 0 to 1, y within -2 to 3), or `"spring"` (`[motion]`'s spring; the duration is then the spring's) | `"ease-out"` |
| `[render]` `gpu` | part of an adapter name, or `"software"` | unset: limen picks |
| `max_blur_radius` | 1 to 256 | unset: no cap |
| `[xwayland]` `enabled` | bool | true |
| `command` | program | `"xwayland-satellite"` |

`[[output]]` entries (none by default; an output with no entry takes its preferred mode, scale 1 and an automatic place):

| Key | Values | Default |
|---|---|---|
| `name` | connector name, e.g. `"DP-1"` | |
| `make`, `model`, `serial` | strings | |
| `mode` | `"2560x1440@144"`; `"2560x1440"` leaves the refresh rate to the compositor; fractional rates (`@59.94`) are allowed | unset: preferred mode |
| `scale` | 0.5 to 4.0 | 1.0 |
| `position` | `{ x = 0, y = 0 }`, logical pixels | unset: automatic |
| `transform` | `"normal"`, `"90"`, `"180"`, `"270"`, `"flipped"`, `"flipped-90"`, `"flipped-180"`, `"flipped-270"` (always a string) | `"normal"` |
| `vrr` | `"off"`, `"on"`, `"fullscreen"` | `"off"` |
| `enabled` | bool | true |
| `primary` | bool: the main monitor, where things go that belong to no monitor yet; without one, the monitor at the layout's origin. At most one entry may set it (the error is at the second) | false |

An entry needs at least one of `name`, `make`, `model`, `serial`, and every one it gives must match; two entries may not select the same way. `LimenConfig::output_for(name, make, model, serial)` returns the first matching entry, `primary_output()` the one marked `primary`. `mode` is the typed `OutputMode { width, height, refresh: Option<f64> }`.

**Reduced motion.** `reduced_motion` in `victi.toml` (`SharedConfig.appearance`) is the one accessibility switch and wins over `[motion]`: `limen_config.motion.resolve(&shared.appearance)` returns the motion to use, with `enabled = false` whenever `reduced_motion` is on, and never turns motion on that `[motion] enabled = false` turned off. With motion off either way the compositor uses no animation shader (`[motion.shaders]`) either. `high_contrast` is not part of `[motion]`.

## `shell.toml`

The shell. Same rules as above; `ShellConfig` holds `bar`, `notifications`, `launcher`, `dock`, `lock`, `wallpaper`, `osd`, `session`, `screenshot`, `clipboard`, `player`, `night_light`, `widgets`, `shell`, `polkit`, `network`, `bluetooth`, `updates` and `components`. The commented default file is `defaults/shell.toml`.

| Key | Values | Default |
|---|---|---|
| `[bar]` `enabled` | bool | true |
| `position` | `"top"` or `"bottom"` | `"top"` |
| `height` | the islands' height, logical pixels, 16 to 256; the bar keeps it and 8 px either side (46 at 30) and grows it when the text needs more | 30 (bar.scn's `island_h`) |
| `outputs` | `"all"` or a non-empty list of connector names | `"all"` |
| `modules_left`, `modules_center`, `modules_right` | lists of `workspaces`, `title`, `clock`, `tray`, `battery`, `network`, `volume`, `night_light`; a module may appear once in all three | `["workspaces", "title"]`, `["clock"]`, `["tray", "night_light", "network", "volume", "battery"]` |
| `[bar.clock]` `format` | strftime string; `%` must start a known conversion | `"%H:%M"` |
| `show_date` | bool | true |
| `[notifications]` `enabled` | bool | true |
| `position` | `"top-left"`, `"top-right"`, `"bottom-left"`, `"bottom-right"` | `"top-right"` |
| `timeout_ms` | 0 to 600000; 0 keeps the popup until dismissed | 5000 |
| `max_visible` | 1 to 20 | 5 |
| `do_not_disturb` | bool: start with do not disturb on (critical popups still show); the shell's switch changes it for the running session only | false |
| `[launcher]` `enabled` | bool | true |
| `terminal` | the program and its arguments, a list; empty: the default terminal (`xdg-terminals.list`, which Settings' Default apps writes), run as `victi-shell terminal` | `[]` |
| `[launcher.files]` `enabled` | bool: the launcher finds files by name too, from the shell's own index of `folders` (`$XDG_CACHE_HOME/victi-shell/files.idx`, 0600); off: no index, no folder read | true |
| `user_folders` | bool: the XDG user folders (Desktop, Documents, Downloads, Music, Pictures, Videos, as `user-dirs.dirs` says) all the way down, and the home folder to `home_depth` | true |
| `home_depth` | 0 to 8: how deep the home folder itself is searched with `user_folders` (0: not at all) | 2 |
| `folders` | more folders, full paths or `~/…`, searched all the way down (other disks and network folders only when listed here) | `[]` |
| `exclude` | globs of names left out (`*`, `?`; with a `/`, of whole paths, `~/` and `**`); a list written replaces the default one | `FilesConfig::DEFAULT_EXCLUDE`: build, VCS and cache folders, `*.pyc`, `*.o`, `*.swp`, `*~`, partial downloads |
| `hidden` | bool: names starting with a dot too | false |
| `max_files` | 1000 to 10000000 | 500000 |
| `locate` | bool: also ask `plocate` for files of the home folder outside `folders` | false |
| `[dock]` `enabled` | bool | true |
| `outputs` | `"all"` or a non-empty list of connector names (as `[bar]`) | `"all"` |
| `pinned` | the programs kept in the dock, in order: desktop file ids (the file name without `.desktop`; a written `.desktop` is dropped), no `/`, no spaces, none twice. The dock's menu and victi-settings write it | `[]` |
| `icon_size` | an icon's size at rest, logical pixels, 24 to 128 | 44 |
| `magnification` | how much the icon under the pointer grows, 1.0 (off) to 2.5 | 1.4 |
| `hide` | `"under-windows"` (shown while no window covers it; otherwise slid below the edge until the pointer comes to it), `"always"`, `"never"` (always shown; windows keep its strip free) | `"under-windows"` |
| `launcher_button` | bool: the button that opens the launcher, first in the dock | true |
| `[lock]` `idle_after` | seconds without input before the screen locks, 0 to 86400; 0 never | 300 |
| `monitors_off_after` | seconds without input before the monitors are powered off, 0 to 86400; 0 never. Counted from the last input like `idle_after` (so by default: locked at 5 minutes, dark at 10). Any input powers them on; an idle inhibitor (a playing video) keeps them on. The lock daemon times it and asks limen over `wlr-output-power-management` | 600 |
| `pam_service` | the PAM service the lock screen checks the password with: a file name in `/etc/pam.d` (letters, digits, `-`, `_`, `.`, not starting with `.`, at most 255 bytes). victi-lock takes only `victi-lock`, `login`, `system-auth`, `system-local-login` and `common-auth` from here and ignores any other name (this file is the user's) | `"victi-lock"` |
| `lock_before_sleep` | bool: lock before the system suspends or hibernates | true |
| `keep_warm` | seconds the lock screen stays ready on the graphics card after an unlock (its device, pipelines, glyphs), 0 to 3600; 0 lets go of it at once. A lock within that time shows its picture sooner; meanwhile the lock daemon keeps what the driver holds (about 120 to 170 MB) | 60 |
| `follow_look` | bool: the lock screen wears the face of the look in use, if it has one (everything around the password field; the field, the password and the keyboard stay the lock's). False: the lock's own face always | true |
| `media_title` | bool: a look's face on the lock screen may show the title of what plays; false: it is told only whether something plays | false |
| `[wallpaper]` `enabled` | bool | true |
| `mode` | `"default"` (the picture VictiDE ships, Tide, which the shell finds in `PREFIX/share/victi/wallpapers/` or its checkout; no path in any file; the gradient where it is missing), `"generated"` (the shell's own gradient), `"picture"` (needs `path`) or `"color"`. A file without `mode` gets `"default"`; one that says `"generated"` keeps the gradient | `"default"` |
| `path` | the picture, a file name (a leading `~` is the home directory); never checked here | `""` |
| `fit` | `"cover"`, `"contain"`, `"center"` or `"tile"`, for `"picture"` and `"default"` | `"cover"` |
| `color` | `"#rrggbb"`, for `mode = "color"` | `"#1e2127"` |
| `background` | `"#rrggbb"` round a contained or centred picture; `""` is the picture's own mean colour | `""` |
| `span` | bool: one picture across every output that has no choice of its own | false |
| `login_screen` | bool: the login screen (victi-greeter) and the lock show this wallpaper too: the session publishes a smaller copy of the picture (the name of one VictiDE ships, a colour as it is) in `/var/lib/victi-greeter-public/UID/` and in its own state directory; `false` removes it there and both show their own backdrop (victi-shell `greeter/README.md`, "Wallpapers") | true |
| `[wallpaper.outputs.NAME]` | one output's own choice by connector name: `mode`, `path`, `fit`, `color`, `background` (its keys default to the table above's defaults, not to its values); a name must not be empty | none |
| `[osd]` `enabled` | bool | true |
| `timeout_ms` | how long the card stays after the last change, 100 to 60000 | 1600 |
| `step` | per cent a volume or brightness key moves, 1 to 25 | 5 |
| `[session]` `enabled` | bool | true |
| `countdown` | seconds before log out, restart and power off go ahead, 1 to 300 | 10 |
| `lock_command` | the program and its arguments that lock the screen, a non-empty list | `["victi-lock"]` |
| `actions` | the actions offered, a non-empty list without repeats of `lock`, `logout`, `suspend`, `hibernate`, `reboot`, `poweroff` | all six |
| `[screenshot]` `enabled` | bool | true |
| `folder` | where pictures go (a leading `~` is the home directory; a relative name lies under it), never checked here; `""` is `$XDG_PICTURES_DIR/Screenshots`, else the pictures folder of `user-dirs.dirs`, else `~/Pictures/Screenshots` | `""` |
| `file_name` | a strftime string (the `[bar.clock]` rules) that ends in `.png` and has no `/` | `"Screenshot_%Y-%m-%d_%H-%M-%S.png"` |
| `copy` | bool: put the picture on the clipboard | true |
| `notify` | bool: say it is saved | true |
| `[clipboard]` `enabled` | bool | true |
| `max_entries` | 1 to 1000 | 50 |
| `max_bytes` | all entries together, 1048576 to 1073741824 | 67108864 |
| `clear_on_lock` | bool | true |
| `keep_pictures` | bool; false keeps text only | true |
| `[player]` `enabled` | bool: the full-screen player (`victi-shell msg player toggle`) | true |
| `lyrics` | bool: synced lyrics from lrclib.net; with it on the artist, title, album and length of what plays are sent there, and nothing is asked while it is off | false |
| `spectrum` | bool: the spectrum of what plays along the player's bottom edge | true |
| `bands` | how many bands the spectrum has, 8 to 48 | 24 |
| `[night_light]` `enabled` | bool: the night light follows `schedule` | false |
| `temperature` | the colour temperature at night, kelvin, 2500 to 6500 (`NIGHT_LIGHT_KELVIN`); 6500 is no tint | 4000 |
| `schedule` | `"times"` (from `from` to `to` every day, local time) or `"manual"` (always, while `enabled`); no sunset or location | `"times"` |
| `from`, `to` | `"HH:MM"` (24 hours; `"7:00"` is read too, written back `"07:00"`): when the evening and the morning fade begin; they must differ while `schedule = "times"` (`TimeOfDay`) | `"21:00"`, `"07:00"` |
| `transition` | minutes each fade lasts, 0 to 120; 0 changes at once | 20 |
| `[widgets]` `enabled` | bool: show the desktop widgets; false hides them and keeps where they were | true |
| `grid` | the step a widget snaps to as it is moved, logical pixels, 1 to 64 | 8 |
| `[widgets.weather]` `enabled` | bool: the weather widget may ask Open-Meteo (the only widget that asks the internet anything); nothing is asked until this is true **and** `location` is written (`WeatherConfig::allowed`) | false |
| `location` | a town or `"latitude, longitude"`, as typed; never found out by itself | `""` |
| `units` | `"metric"` or `"imperial"` | `"metric"` |
| `[[widgets.item]]` | one widget: `id` (1 to 64 of letters, digits, `-`, `_`; unique), `type` (a name; one this version does not know is kept), `output` (the monitor: make and model, or with the connector, or the connector), `x`, `y` (logical pixels from the output's corner, ±100000), `size` (`"s"`, `"m"`, `"l"`, `"xl"`: 2 × 2, 4 × 2, 4 × 4, 6 × 4 cells of 72 px with 16 between; `WidgetSize`), `options` (a table of switches, integers, words and lists of words; `WidgetOption`) | none |
| `[shell]` `host` | bool: run the scenes in shared `scaena host` processes; false: a process each | true |
| `[polkit]` `agent` | bool: the shell is the session's polkit authentication agent (victi-shell `polkit/`); it stays passive while another agent holds the session and takes over when that one goes; false: the shell runs none (`PolkitConfig`) | true |
| `[network]` `agent` | bool: the shell is the session's NetworkManager secret agent (victi-shell `netagent/`: it asks for a network's password); passive while another agent runs (nm-applet), taking over when it goes; false: the shell asks for none (`NetworkConfig`) | true |
| `[bluetooth]` `agent` | bool: the same dialog is BlueZ's default pairing agent; passive while another runs (blueman-applet) (`BluetoothConfig`) | true |
| `[updates]` `check` | bool: count the pending updates (the bar's indicator and sheet); off by default because the default command asks the mirrors (`UpdatesConfig`) | false |
| `interval` | hours between two looks, 1 to 168 | 6 |
| `command` | what counts them, a non-empty list: a program printing a line an update (`name old -> new`), exiting 0, or 2 for none (checkupdates) | `["checkupdates"]` |
| `aur_command` | a second count (an AUR helper's, `["paru", "-Qua"]`); empty for none | `[]` |
| `action` | what "Update…" runs, a non-empty list | `["victi-shell", "terminal", "--", "sudo", "pacman", "-Syu"]` |
| `[components]` | `name = { enabled = true, scene = "path" }`; names are letters, digits, `-` and `_`; `scene` is required, `enabled` defaults to true; `wallpaper`, `osd`, `session`, `screenshot`, `clipboard`, `player`, `night_light`, `host`, `polkit` and `netagent` are taken by the built-in features (not `widgets`: a component of that name, from before `[widgets]`, still loads) and are errors here (`BUILTIN_COMPONENTS`) | empty |

Modules: the default is the whole bar of `victi-shell/bar/` (`workspaces` and `title` left, `clock` in the middle, `tray`, `night_light`, `network`, `volume` and `battery` right); a module whose data source is missing takes no room, so the list is safe on any machine. A file that sets a side keeps the defaults of the sides it does not set, so moving `clock` to `modules_left` also needs `modules_center = []`, and putting `tray` on the left also needs `modules_right` set; the error says so. The scene path of a component is not checked here; the supervisor resolves it.

The features (`schema/features.rs`) have the shell's own values as defaults. Files and folders are checked when the shell uses them, not when this crate reads the file: a `path` that is missing or not a picture is the shell's error at the moment it shows it, and the folder of screenshots is made when one is taken. What is checked here is the enums, the ranges, the colours, that `mode = "picture"` has a `path`, that `actions` is not empty or repeated, and that `file_name` is a plain `.png` name. `WallpaperConfig::choice_for(output)` gives an output's own choice or the common one. The keys that are not here on purpose: a place for the on-screen display (the card is anchored in its scene) and keeping the clipboard history on disk (it is in memory only). `[player] lyrics` is off by default and only says whether the shell may ask lrclib.net; where lyrics come from is not a setting (no other address can be written here).

`[night_light]` is `NightLightConfig { enabled, temperature, schedule, from, to, transition }`; `from` and `to` are `TimeOfDay` (hour and minute, `minutes()` since midnight, written `"HH:MM"`). This crate only defines the keys: victi-shell's supervisor reads them and sets the gamma ramps of every output through `wlr-gamma-control` (victi-shell `docs/architecture.md`, "The night light"); what the times mean across midnight and daylight-saving changes is said there. The schedule is fixed times only; sunset and sunrise from a location are not here, on purpose for now.

`[widgets]` is `WidgetsConfig { enabled, grid, weather, items }` (`schema/widgets.rs`). This crate only reads and checks the keys: victi-shell writes `[[widgets.item]]` itself from its edit mode (with `toml_edit`, the comments kept) and decides what each type shows, its sizes, its options' defaults and which output an item's `output` names (victi-shell `docs/architecture.md`, "The desktop widgets"). Unknown types and options are kept, so a file written by a later version loses nothing here.

`[lock]` is `LockConfig { idle_after, monitors_off_after, pam_service, lock_before_sleep, keep_warm, follow_look, media_title }`; `idle_timeout()` gives `idle_after` and `monitors_off_timeout()` gives `monitors_off_after` as an `Option<Duration>`, `None` for 0, and `keep_warm_for()` gives `keep_warm` as a `Duration`. This crate only defines the keys: the launcher (idle and sleep) and `victi-lock` (PAM, idle, the monitors' power) read them. Whether the PAM service file exists is not checked here, since the file is read on the machine that locks.

## The freedesktop files (`xdg`)

`src/xdg/` reads what every program, VictiDE's or not, picks another program by. They are not VictiDE's files and are not validated or watched here: the module reads them when asked, and its writers return a file's new text for the caller to write (Settings, atomically, in `$XDG_CONFIG_HOME`; never a system file).

| | Standard | Files | Used by |
|---|---|---|---|
| `Dirs`, `Applications`, `Entry` | Base Directory, Desktop Entry | `applications/` of `$XDG_DATA_HOME` and `$XDG_DATA_DIRS` (folders inside them give ids such as `kde-okular.desktop`); the first entry of an id wins, `Hidden=true` deletes it; installed = `Type=Application`, the program of `Exec` and `TryExec` on the `PATH`; shown = installed, not `NoDisplay`, `OnlyShowIn`/`NotShowIn` against `XDG_CURRENT_DESKTOP` | all below |
| `mimeapps` | MIME Applications Associations | `$desktop-mimeapps.list` and `mimeapps.list` of `$XDG_CONFIG_HOME`, `$XDG_CONFIG_DIRS`, then of each `applications/` (with `defaults.list` and the folder's `mimeinfo.cache` order) | Settings (Default apps), the shell (a screenshot's Open) |
| `terminals` | xdg-terminal-exec (proposed) | `$desktop-xdg-terminals.list` and `xdg-terminals.list` of `$XDG_CONFIG_HOME`, `$XDG_CONFIG_DIRS`, `xdg-terminal-exec/` of the data folders; entries in `TerminalEmulator` | Settings, `victi-shell terminal` (metator's Super+Return, the launcher's and dock's `Terminal=true` entries) |
| `exec` | Desktop Entry, "The Exec key" | — | the shell, Settings |

**The default of a type** is the first entry of the `[Default Applications]` lists, file by file in that order, that is installed; with none, the first association (added associations and the folders' own entries, less removed ones, level by level). The specification also asks that a default be associated with its type; GLib (xdg-desktop-portal's OpenURI, GTK programs) and xdg-utils (`xdg-open`) do not check it, and this module gives their answer, so a link opens in the same program whoever opens it. `tests/xdg.rs` checks the answers against `gio mime` and `xdg-mime query default` on the same folders, when they are installed. The one difference, on purpose: a default whose entry the user deleted (`Hidden=true`) is passed over here; GLib and xdg-utils still name it.

**Writing a default** (`mimeapps::with_default`): every type of the group gets `TYPE=ID;` in `[Default Applications]` (the line replaced where it is, else added after the group's last key, else the group made at the end), the id first in `[Added Associations]` of the types its entry does not list (so it is associated, as the specification asks), and out of `[Removed Associations]` of the group's types. Every other line, comment and blank line keeps its place. A desktop-specific file of the user's (`victi-mimeapps.list`) overrides `mimeapps.list`, so where it names a default of the group already, that line is changed too (`with_default_where_named`); it is never made.

**The terminal** is the first entry the lists name that is installed and a `TerminalEmulator` (its `OnlyShowIn` aside); else foot when installed (VictiDE's terminal before there was a choice), else the first `TerminalEmulator` entry this desktop shows by folder and id, those a list excludes (`-ID`) apart. A command runs in it after `X-TerminalArgExec` (`-e` when the entry does not say). `terminals::with_first` puts an id first in a list, keeping the rest.

## Open

- Per-device input rules in `limen.toml` (today one `[input.pointer]` and one `[input.touchpad]` for all devices).
- Gesture bindings. Rule matchers beyond app id and title (window role, whether a window is a dialog).
- Where per-monitor workspace names and rules go when Luau scripting arrives.
