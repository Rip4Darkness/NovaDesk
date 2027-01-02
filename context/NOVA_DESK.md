# Nova Desk project context

Updated January 2, 2027 (Toronto). Short current state, loaded into every chat. Keep details in the files below.

## Current state

- **Latest release:** v1.1.1, January 2, 2027. Dev work is on `dev/v1.0.0`. Builds are made locally with `tools/build.sh` and the owner's PC runs them.
- **Branches:** pushing `beta` publishes a beta (Discord calls and taskbar widgets are in it). Only when the owner says so, and after the owner's PC has the build. `main` is the Rust app and holds the latest release. `legacy-nova-desk` keeps the friend's old C# app as it was: never change or delete it.
- **Repository:** `Rip4Darkness/NovaDesk`, public so that the updater works without signing in.
- **Next:** see the newest entry in [NOVA_DESK_HANDOFF.md](NOVA_DESK_HANDOFF.md).

## The app

- A quality-of-life app for Windows, made to share with other people: a notch at the top of the screen with calls, music, volume, a focus timer, to-dos, clipboard, files, apps, PC usage and Steam, widgets on the taskbar, plus one settings window.
- Rust with [Slint](https://slint.dev) 1.19. Native, no browser engine, and drawn on the processor (`vendor/` has Slint's renderer with our changes), so never with the graphics driver.
- `ui/`: the interface. `theme.slint` (colours and timings), `controls.slint` (buttons, switches, sliders), `board.slint` (the dashboard and what is in its boxes), `state.slint` (everything shared with Rust), `notch.slint`, `strip.slint` (taskbar widgets), `window.slint`, `app.slint` (tray and exports).
- `src/`: the logic. `demo.rs` draws every page with made-up data.
- Jarvis is a separate app. It counts as open when its local pipe exists. Its chat, clips and reminders will come through a Nova Desk plugin for Jarvis, which is not built yet.

## Where things live

- [NOVA_DESK_HANDOFF.md](NOVA_DESK_HANDOFF.md): session log, newest first.
- [ROADMAP.md](ROADMAP.md): planned work. [RELEASING.md](RELEASING.md): how to ship.
- [NOVA_DESK_DESIGN.md](NOVA_DESK_DESIGN.md): design decisions.
- [ARCHIVE.md](ARCHIVE.md) and [HANDOFF_ARCHIVE.md](HANDOFF_ARCHIVE.md): history, search only.
