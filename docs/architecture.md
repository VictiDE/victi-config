# victi-config architecture

## Role

One place defines what can be configured, what the defaults are and how a file from an older version is read. Every part of VictiDE depends on this crate rather than parsing TOML itself, so a person editing a file and the future settings program change the same thing, and a wrong value is reported the same way everywhere.

## Files

All under `~/.config/victi/`. A missing file means defaults.

| File | Read by | Holds |
|---|---|---|
| `victi.toml` | everything | appearance shared by all parts: light or dark, accent colour, font, font size, reduced motion, high contrast |
| `limen.toml` | `limen` (not yet defined) | outputs (mode, scale, position, VRR), input devices, keyboard layouts |
| `metator.toml` | `metator` | key and pointer bindings, layout parameters, window rules, the starting mode |
| `shell.toml` | `victi-shell` (not yet defined) | bar contents, notification behaviour, lock timeouts |

## Layout

```
victi-config/
  Cargo.toml
  src/
    lib.rs
    schema/
      shared.rs  limen.rs  metator.rs  shell.rs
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

Actions: `close-window`, `focus-left|right|up|down`, `move-column-left|right`, `toggle-mode`, `toggle-floating`, `switch-workspace-up|down`, `consume-into-column-left|right`, `expel-from-column`, `grow-column`, `shrink-column`, `move-window-to-workspace-up|down`, `focus-output-left|right`, `spawn`.

Decisions:

- **Bindings are structured tables**, not strings: `chord` and `action` (a name) plus the arguments of that action as further keys. In code, `Action` is an enum whose variants carry their arguments, so new actions and arguments are added without changing the shape.
- **A `[[bindings]]` list in a file replaces the default list** as a whole; it is not merged per chord. A chord may be bound only once.
- Chords are case-insensitive, modifier order does not matter; they are stored in a canonical form (`Super+Shift+Return`). Key names are XKB-style (`Return`, `Page_Up`, `comma`) plus letters, digits and `F1` to `F24`. The names live in one table in `schema/metator.rs`, which the parser validates against and which also gives each key its xkb keysym as a plain number: `Chord::keysym()` (letters are their lower-case code point, `Return` is 0xff0d, `F1` is 0xffbe, and so on). `Modifiers` has `has_super`, `has_ctrl`, `has_alt` and `has_shift`. Consumers map these to their own protocol (masks, bitfields) and do not keep key tables of their own; there is no dependency on xkbcommon.
- The watcher watches the directory (so rename-into-place saves are seen), creates it if missing, reads after 100 ms of quiet, and delivers `Updated` only when the value changed or the file became valid again after an error. The first event after start is the initial state.
- Older versions are migrated in memory when read; rewriting files on disk (`migrate` subcommand, backups) is not built yet.

## Open

- The exact keys of `limen.toml` and `shell.toml`.
- Pointer and gesture bindings, window rules.
- Where per-monitor workspace names and rules go when Luau scripting arrives.
