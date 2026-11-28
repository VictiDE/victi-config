# victi-config

The shared settings schema of VictiDE: the Rust types, the default files, the loader that watches `~/.config/victi/`, and the migrations between schema versions. `limen`, `metator`, `victi-shell` and `victi-portal` all read settings through this crate.

- License: GPL-3.0
- Design: [docs/architecture.md](docs/architecture.md)

## Status

Milestone 1 is in place:

- `victi.toml` (shared appearance) and `metator.toml` (mode, columns layout, key bindings), every key with a default in code. Binding actions cover focus, columns (move, consume, expel, grow, shrink), workspaces and outputs, spawn; the full list is in `docs/architecture.md`.
- `Chord::keysym()` and `Modifiers::has_*`: the xkb keysym of a chord's key as a plain number, from the same table the parser validates against, so consumers keep no key tables of their own.
- `load_dir` / `load_file` / `load_str`: validate and layer over defaults; a missing file means defaults; unknown keys are errors with file, line and column.
- `watch` / `watch_channel`: a whole new validated value on every change, or the error with the last good value kept; editor save patterns are debounced.
- `migrate`: the mechanism (a chain of steps keyed by version), with no steps yet. Files newer than the supported version are a clear error.
- `victi-config check [FILE...]` and `victi-config defaults <victi|metator>`.

Not yet defined: `limen.toml`, `shell.toml`, `victi-config migrate` and `schema` (JSON Schema export).

```
cargo test
cargo clippy --all-targets -- -D warnings
```
