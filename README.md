# Nova Desk

A notch for the top of your Windows screen. It shows the time, and opens into your music, volume for each app, a focus timer, to-dos with reminders, clipboard history, a file shelf, your apps, PC usage and your Steam games. Everything is set up from one small settings window.

Nova Desk is written in Rust with [Slint](https://slint.dev). It uses no browser engine, and it never touches your games: while you play, your mouse goes straight through it.

> The new version is still being built. There is no release to download yet.

## Install

When a release is out, download `NovaDesk-Setup.exe` from [Releases](https://github.com/Rip4Darkness/NovaDesk/releases) and run it. It installs to `Documents/Nova-Desk` for your account only, without asking for administrator rights, and updates itself from this page.

## Build it

You need [Rust](https://rustup.rs).

| Command | What it does |
| --- | --- |
| `cargo run` | Builds and starts it on Windows, without installing it |
| `cargo test` | Runs the tests |
| `cargo run -- --demo shots` | Draws every page with made-up data into `shots/`, on Windows or Linux |
| `cargo build --release --target x86_64-pc-windows-gnu` | Builds the Windows app from Linux |

## Find your way around

- `ui/`: the interface
- `src/`: the logic, with everything that talks to Windows in `src/win/`
- `context/`: what is planned, what is done, the design decisions, and how to release
- `AGENTS.md`: the rules for AI agents working here

## Credits

Made with [Slint](https://slint.dev). Interface guidance from [unslop](https://github.com/heydamir/unslop) by Damir Sokolovsky, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
