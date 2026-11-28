# victi-config architecture

## Role

One place defines what can be configured, what the defaults are and how a file from an older version is read. Every part of VictiDE depends on this crate rather than parsing TOML itself, so a person editing a file and the future settings program change the same thing, and a wrong value is reported the same way everywhere.

## Files

All under `~/.config/victi/`. A missing file means defaults.

| File | Read by | Holds |
|---|---|---|
| `victi.toml` | everything | appearance shared by all parts: light or dark, accent colour, font, font size, reduced motion, high contrast |
| `limen.toml` | `limen` | outputs (mode, scale, position, VRR), input devices, keyboard layouts |
| `metator.toml` | `metator` | key and pointer bindings, layout parameters, window rules, the starting mode |
| `shell.toml` | `victi-shell` | bar contents, notification behaviour, lock timeouts |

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
    bin/victi-config.rs   `check`, `defaults`, `migrate`, `schema`
  defaults/            the shipped default files, with comments
  tests/
    files/             good and bad examples, old versions
```

## Rules

- **Defaults are complete.** Every key has a default in code; the files in `defaults/` are generated from it and exist so a person has something to read.
- **A bad value never takes the desktop down.** On an invalid file the parts keep their last good settings, and the error (file, line, expected) is shown to the user.
- **Changes apply live.** `watch` hands each part a whole new validated value; the part compares and applies what differs.
- **Versions.** Each file carries `version = N`. `migrate` rewrites an older file in place, keeping comments where it can, and keeps a backup.
- **The schema is exportable** as JSON Schema, for the settings program and for editors.

## Tests

- Every default file loads and equals the defaults in code.
- Each bad example gives the expected error with the right line.
- Each old-version example migrates to the current one.

## First milestone

`victi.toml` with accent colour and light or dark, `metator.toml` with key bindings, the loader and the watcher. No migrations yet: the version is 1.

## Open

- The exact keys of each file.
- Whether key bindings name actions as strings or as structured tables.
- Where per-monitor workspace names and rules go when Luau scripting arrives.
