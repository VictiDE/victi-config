# victi-config: reference

The detail that the [README](../README.md) leaves out, as it stood in the README before 0.3.0: every feature at length, options, and how the tests are run. Where this page and the code disagree, the code is right.

The shared settings schema of VictiDE: the Rust types, the default files, the loader that watches `~/.config/victi/`, and the migrations between schema versions. `limen`, `metator`, `victi-shell` and `victi-portal` all read settings through this crate.

- Design: [docs/architecture.md](architecture.md)

## Status

Milestone 1 is in place, `limen.toml` and `shell.toml` are defined, and `metator.toml` holds window rules, pointer bindings, focus options and window frames:

- `victi.toml` (shared appearance) and `metator.toml` (mode, columns layout, key bindings), every key with a default in code. Binding actions cover focus, columns (move, consume, expel, grow, shrink), workspaces and outputs, maximize and fullscreen, the window switcher and the overview, spawn; the full list is in `docs/architecture.md`.
- `[layout]` (default, cycle, master-stack and spiral parameters), `[columns]` `centre` and `presets`, `[stacking]` (snapping, magnetic edges, remembered places), `[[workspaces]]` (named workspaces), four more keys on `[[rules]]` (`layout`, `always_on_top`, `all_workspaces`, `snap`) and metator's own actions with their chords (layouts, swapping, masters, column widths, tabs, snapping, always on top, workspaces to outputs, the scratchpad; `set-layout` takes `layout = "..."`, `focus-workspace` a number or a name): reference in [docs/architecture.md](architecture.md#layouts-stacking-and-named-workspaces-in-metatortoml); example in `tests/files/good-metator-layout.toml`.
- `[frames]` and `[[frames.rules]]` of `metator.toml` (`FramesConfig` with the typed `FrameButtons` and `TiledFrame`, `FrameRule`): reference in [docs/architecture.md](architecture.md#frames-in-metatortoml); example in `tests/files/good-metator-frames.toml`.
- `[focus]`, `[[pointer_bindings]]` and `[[rules]]` of `metator.toml` (`FocusConfig`, `PointerBinding` with the typed `PointerChord`, `Rule` with `Pattern`): reference in [docs/architecture.md](architecture.md#window-rules-pointer-bindings-and-focus-in-metatortoml); example in `tests/files/good-metator-rules.toml`.
- `limen.toml` (`LimenConfig`: keyboard, pointer and touchpad, outputs, cursor, motion, render, Xwayland) and `shell.toml` (`ShellConfig`: bar, notifications, launcher, lock, wallpaper, on-screen display, session menu, screenshots, clipboard history, player, night light, desktop widgets, `[shell] host`, `[polkit] agent`, `[network] agent`, `[bluetooth] agent`, `[updates]`, extra components). Reference: [docs/architecture.md](architecture.md#limentoml); defaults in `defaults/`, examples in `tests/files/good-limen.toml`, `good-shell.toml` and `good-shell-features.toml`.
- The defaults make a usable session without any overlay: the whole bar (`workspaces`, `title`, `clock` with the date, `tray`, `network`, `volume`, `battery`), `Super+D` / `Super+L` / `Super+N` / `Super+B` for the launcher, the lock, the notification centre and the bar from the keyboard, and `[notifications] do_not_disturb = false`.
- `Chord::keysym()`, `Chord::key_names()` and `Modifiers::has_*`: the xkb keysym of a chord's key as a plain number, and the list of accepted key names (letters, digits, F1 to F24 and a table that includes `Print` and the `XF86Audio*` and `XF86MonBrightness*` keys), from the same table the parser validates against, so consumers keep no key tables of their own.
- `switch-layout` (`keyboard_layout = "next"` or a layout's number) is a binding action with no default chord; `[[output]]` of `limen.toml` has `primary` (at most one entry), and `[wallpaper]` of `shell.toml` the shell's wallpaper, by default (`mode = "default"`) the picture VictiDE ships, which victi-shell finds where it is installed (docs/architecture.md).
- The defaults bind the volume, microphone and backlight keys, `Print`, `Super+Shift+S`, `Super+Shift+W`, `Super+Escape`, `Super+V`, `Super+Alt+M` and `XF86AudioMedia` to `victi-shell msg ...`.
- `[look] id` of `victi.toml` (`LookConfig`, default `victi`) and the `look` module: `look.toml` manifests and their kinds (style, parts, shell), what no look may replace, a style's values written into the shell's `lib/` scenes (only `let`s whose value there is one literal), what a look's folder holds and asks for (`look::scan`: no logic in a style, programs and network use found in parts and shells, the content hash), the person's approvals, and suggested settings checked against their file. victi-session's `docs/looks.md` has the format.
- `load_dir` / `load_file` / `load_str`: validate and layer over defaults; a missing file means defaults; unknown keys are errors with file, line and column.
- `watch` / `watch_channel`: a whole new validated value on every change, or the error with the last good value kept; editor save patterns are debounced.
- `migrate`: the mechanism (a chain of steps keyed by version), with no steps yet. Files newer than the supported version are a clear error.
- `victi-config check [FILE...]` and `victi-config defaults <victi|metator|limen|shell>`.

Regular expressions in rules are not compiled here (no `regex` dependency): see the architecture document.

Not yet defined: `victi-config migrate` and `schema` (JSON Schema export).

```
cargo test
cargo clippy --all-targets -- -D warnings
```
