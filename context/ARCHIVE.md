# Nova Desk archive

Detail for finished work, by version. Search with grep.

## v1.0.0 (in progress, not released)

- **Interface:** every notch page and settings panel exists in Slint and draws with made-up data (`ui/`, `src/demo.rs`). Checked as pictures on Linux only.
- **Windows side:** the overlay, settings, keybinds, music, volume, clipboard, files, apps, PC usage, Steam, reminders, tray, installer and updater are connected (`src/app.rs`, `src/win/`). Checked under Wine: start, hover, click, Alt+N, maximise and restore, installing, a second start and uninstalling. Everything else still needs real Windows.
- **Keybinds:** changeable, resettable and switchable. A switched-off shortcut was checked under Wine to do nothing.
- **Windows look:** sets up seven Windhawk mods for four looks (`src/looks.rs`, `src/win/looks.rs`). Windhawk 1.7 and 2.0 keep mods in the same registry key, `HKLM\SOFTWARE\Windhawk\Engine\Mods\<id>`. Only 2.0 has `windhawk-cli.exe`, which can add missing mods. Changes run in a second copy of the app started as administrator with `--looks`. Checked under Wine: apply, change look, put back, and refusing bad input. The 2.0 tool was run in Wine too and writes the same values. Not yet tried against a running Windhawk.
- **Blurred box over the screen (fixed, needs a check on the PC that had it):** Windhawk's Translucent Windows blurred the notch's whole, mostly empty window, because winit gives every window a title bar style. The notch now has no frame styles, and any effect put on it is cleared once.
