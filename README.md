<p align="center">
  <img src="docs/pictures/victide-logo.svg" alt="VictiDE logo" height="112">
</p>

<h1 align="center">victi-config</h1>

<p align="center">The VictiDE settings: schema, defaults, loader and checker shared by every part.</p>

victi-config is the settings of VictiDE, a Wayland desktop environment written in Rust: the Rust types of the four settings files, their defaults, the loader that validates and watches them, and a small command-line checker. Every other part reads `~/.config/victi/` through this crate, so a key means the same thing everywhere and a mistake is reported the same way.

```mermaid
flowchart TD
    victi_session["victi-session<br/>launcher: starts the parts, keeps them running"]
    apps["applications<br/>X11 programs through xwayland-satellite"]
    limen["limen<br/>compositor"]
    limen_protocols["limen-protocols<br/>the limen_* protocol XML that limen and its clients share"]
    metator["metator<br/>window manager"]
    victi_shell["victi-shell<br/>bar, dock, lock, ..."]
    victi_portal["victi-portal<br/>screenshots, screen casts"]
    xdp["xdg-desktop-portal"]
    scaena["scaena<br/>scene runtime: draws their frames, panels and dialogs"]
    victi_settings["victi-settings<br/>the Settings window"]
    victi_config["victi-config<br/>settings schema and defaults"]
    files[("~/.config/victi/*.toml")]

    victi_session -->|"starts"| limen
    victi_session -.->|"starts"| metator
    victi_session -.->|"starts"| victi_shell
    victi_session -.->|"starts"| victi_portal
    apps -->|"Wayland"| limen
    metator -->|"window management, one client only"| limen
    victi_shell -->|"layer shell, glass"| limen
    victi_portal -->|"screen capture"| limen
    victi_portal <-->|"D-Bus"| xdp
    limen --- limen_protocols
    metator -->|"drawn with"| scaena
    victi_shell -->|"drawn with"| scaena
    victi_portal -->|"drawn with"| scaena
    victi_settings -->|"drawn with"| scaena
    victi_settings -->|"writes"| files
    files -->|"read by every part through"| victi_config

    classDef here stroke:#888,stroke-width:4px
    class victi_config here
```

You are here: **victi-config** (the node with the thick border). Solid arrows point from a client to what it uses; the launcher starts every part.

## Status

Version 0.3.0 (all nine VictiDE repositories carry the same version and are released together). Linux on Wayland, x86_64. Tested by the project's own suites on software Vulkan (lavapipe) and on one desktop computer: an NVIDIA GeForce RTX 4060 with NVIDIA's proprietary driver, one monitor, an Arch-based system. **Not tested:** AMD and Intel graphics (Mesa's drivers), laptops, more than one real monitor, sleep and resume, and a real screen reader.

## What it does

- Four files, each optional, every key with a default in code: `victi.toml` (appearance and the look), `metator.toml` (windows, layouts, key bindings, rules), `limen.toml` (keyboard, pointer, outputs, rendering) and `shell.toml` (bar, dock, launcher, notifications, lock and the rest).
- The defaults alone make a usable session: no file is needed.
- Loading validates: an unknown key or a wrong value is an error with file, line and column.
- Watching gives a whole new validated value on every change; after a mistake the last good value stays in force.
- Edits that keep your comments and order, which the Settings window uses.
- The format of looks (`look.toml`) and the checks made before one is applied.
- The freedesktop.org default applications (`mimeapps.list`, `xdg-terminals.list`), read for the shell and the window manager.

## Install

victi-config is installed as one of VictiDE's packages, together with the others and at the same version. On Arch Linux, from the AUR:

```
yay -S victi          # the meta package: builds and installs every part
```

This repository becomes the package `victi-config`: the checker and the default files in `/usr/share/victi/defaults/`. Without an AUR helper, building from source and the build dependencies: [victi-session, "Install"](https://github.com/VictiDE/victi-session#install).

From source, the repositories build against each other by relative path, so they sit side by side:

```
git clone https://github.com/VictiDE/victi-session.git
sh victi-session/dev/setup.sh       # clones the other eight repositories next to it
cd victi-config && cargo build --release
```

This crate depends on no other VictiDE repository and also builds on its own.

## Use

```
victi-config check                  # validate the files in ~/.config/victi
victi-config check FILE...          # or the files named
victi-config defaults metator       # print a default file: victi, metator, limen or shell
```

To change something by hand, copy a default file and edit it (or use the Settings window, which does the same for you):

```
mkdir -p ~/.config/victi
victi-config defaults victi > ~/.config/victi/victi.toml
```

```toml
[appearance]
scheme = "light"
accent = "#5b8def"
```

## Documentation

| | |
|---|---|
| [docs/architecture.md](docs/architecture.md) | the design and the reference of every table and key of the four files |
| [docs/reference.md](docs/reference.md) | details kept out of this page: what the crate offers, part by part |
| [defaults/](defaults/) | the default files, with every key commented |

The files are explained for users in victi-session's manual, chapter 6.

## Tests

```
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

## Known limits

- There is no `victi-config migrate` and no export of the schema (JSON Schema).
- Regular expressions in window rules are not compiled here; the window manager does that.
- A list in a file (`[[bindings]]`, for example) replaces the whole default list; it is not merged with it.

## Contributing and security

Report a problem in the issue tracker of the repository it belongs to; when it is not clear which part is at fault, use [victi-session's](https://github.com/VictiDE/victi-session/issues) and attach the output of `victi-session --version --all`. Changes come as pull requests against `main`. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` should pass.

Do not open a public issue for a vulnerability. Use GitHub's private vulnerability reporting on this repository: the Security tab, "Report a vulnerability".

## Licence

GPL-3.0-only: [LICENSE](LICENSE) is the text of the GNU General Public License, version 3.

Logo: the VictiDE logo (`docs/pictures/victide-logo.svg`) is VictiDE's own artwork, Copyright (C) 2026 The VictiDE authors, under the GNU General Public License, version 3, as victi-settings (where it ships) records it.
