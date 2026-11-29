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
| `shell.toml` | `victi-shell` | bar contents, notification behaviour, launcher, screen lock, extra components |

## Layout

```
victi-config/
  Cargo.toml
  src/
    lib.rs
    schema/
      shared.rs  limen.rs  metator.rs  rules.rs  frames.rs  shell.rs
    load.rs            read, validate, layer over defaults
    watch.rs           file changes -> a new validated value, or an error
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
```

`metator.toml`:

```toml
version = 1
mode = "tiling"          # "tiling" | "stacking", at start
[columns]
default_width = 0.5      # fraction of usable width, 0.1 to 1.0
gap = 8.0                # logical pixels
outer_gap = 8.0
[[bindings]]
chord = "Super+Return"   # modifiers (Super, Ctrl, Alt, Shift) + one key
action = "spawn"
command = ["foot"]       # only for spawn
```

Actions: `close-window`, `focus-left|right|up|down`, `move-column-left|right`, `toggle-mode`, `toggle-floating`, `switch-workspace-up|down`, `consume-into-column-left|right`, `expel-from-column`, `grow-column`, `shrink-column`, `move-window-to-workspace-up|down`, `focus-output-left|right`, `toggle-maximize`, `toggle-fullscreen`, `move-window-to-output-left|right`, `switcher-next`, `switcher-previous`, `toggle-overview`, `focus-workspace`, `spawn`. `spawn` takes `command = [...]` and `focus-workspace` takes `workspace = N` (from 1); no other action takes an argument, and an argument on the wrong action is an error.

Decisions:

- **Bindings are structured tables**, not strings: `chord` and `action` (a name) plus the arguments of that action as further keys. In code, `Action` is an enum whose variants carry their arguments, so new actions and arguments are added without changing the shape.
- **A `[[bindings]]` list in a file replaces the default list** as a whole; it is not merged per chord. A chord may be bound only once.
- Chords are case-insensitive, modifier order does not matter; they are stored in a canonical form (`Super+Shift+Return`). Key names are XKB-style (`Return`, `Page_Up`, `comma`) plus letters, digits and `F1` to `F24`. The names live in one table in `schema/metator.rs`, which the parser validates against and which also gives each key its xkb keysym as a plain number: `Chord::keysym()` (letters are their lower-case code point, `Return` is 0xff0d, `F1` is 0xffbe, and so on). `Modifiers` has `has_super`, `has_ctrl`, `has_alt` and `has_shift`. Consumers map these to their own protocol (masks, bitfields) and do not keep key tables of their own; there is no dependency on xkbcommon.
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

An entry needs at least one of `name`, `make`, `model`, `serial`, and every one it gives must match; two entries may not select the same way. `LimenConfig::output_for(name, make, model, serial)` returns the first matching entry. `mode` is the typed `OutputMode { width, height, refresh: Option<f64> }`.

**Reduced motion.** `reduced_motion` in `victi.toml` (`SharedConfig.appearance`) is the one accessibility switch and wins over `[motion]`: `limen_config.motion.resolve(&shared.appearance)` returns the motion to use, with `enabled = false` whenever `reduced_motion` is on, and never turns motion on that `[motion] enabled = false` turned off. `high_contrast` is not part of `[motion]`.

## `shell.toml`

The shell. Same rules as above; `ShellConfig` holds `bar`, `notifications`, `launcher`, `lock` and `components`. The commented default file is `defaults/shell.toml`.

| Key | Values | Default |
|---|---|---|
| `[bar]` `enabled` | bool | true |
| `position` | `"top"` or `"bottom"` | `"top"` |
| `height` | logical pixels, 16 to 256 | 40 (the height of `bar.scn`) |
| `outputs` | `"all"` or a non-empty list of connector names | `"all"` |
| `modules_left`, `modules_center`, `modules_right` | lists of `workspaces`, `title`, `clock`, `tray`, `battery`, `network`, `volume`; a module may appear once in all three | `["workspaces", "title"]`, `["clock"]`, `["tray", "network", "volume", "battery"]` |
| `[bar.clock]` `format` | strftime string; `%` must start a known conversion | `"%H:%M"` |
| `show_date` | bool | true |
| `[notifications]` `enabled` | bool | true |
| `position` | `"top-left"`, `"top-right"`, `"bottom-left"`, `"bottom-right"` | `"top-right"` |
| `timeout_ms` | 0 to 600000; 0 keeps the popup until dismissed | 5000 |
| `max_visible` | 1 to 20 | 5 |
| `do_not_disturb` | bool: start with do not disturb on (critical popups still show); the shell's switch changes it for the running session only | false |
| `[launcher]` `enabled` | bool | true |
| `terminal` | the program and its arguments, a list | `["foot"]` |
| `[lock]` `idle_after` | seconds without input before the screen locks, 0 to 86400; 0 never | 300 |
| `pam_service` | the PAM service the lock screen checks the password with: a file name in `/etc/pam.d` (letters, digits, `-`, `_`, `.`, not starting with `.`, at most 255 bytes) | `"victi-lock"` |
| `lock_before_sleep` | bool: lock before the system suspends or hibernates | true |
| `[components]` | `name = { enabled = true, scene = "path" }`; names are letters, digits, `-` and `_`; `scene` is required, `enabled` defaults to true | empty |

Modules: the default is the whole bar of `victi-shell/bar/` (`workspaces` and `title` left, `clock` in the middle, `tray`, `network`, `volume` and `battery` right); a module whose data source is missing takes no room, so the list is safe on any machine. A file that sets a side keeps the defaults of the sides it does not set, so moving `clock` to `modules_left` also needs `modules_center = []`, and putting `tray` on the left also needs `modules_right` set; the error says so. The scene path of a component is not checked here; the supervisor resolves it.

`[lock]` is `LockConfig { idle_after, pam_service, lock_before_sleep }`; `idle_timeout()` gives `idle_after` as an `Option<Duration>`, `None` for 0. This crate only defines the keys: the launcher (idle and sleep) and `victi-lock` (PAM) read them. Whether the PAM service file exists is not checked here, since the file is read on the machine that locks.

## Open

- Per-device input rules in `limen.toml` (today one `[input.pointer]` and one `[input.touchpad]` for all devices).
- Gesture bindings. Rule matchers beyond app id and title (window role, whether a window is a dialog).
- Where per-monitor workspace names and rules go when Luau scripting arrives.
