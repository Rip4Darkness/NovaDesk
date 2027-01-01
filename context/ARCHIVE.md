# Nova Desk archive

Detail for finished work, by version. Search with grep.

## v1.0.0 (in progress, not released)

- **Interface:** every notch page and settings panel exists in Slint and draws with made-up data (`ui/`, `src/demo.rs`). Checked as pictures on Linux only.
- **Windows side:** the overlay, settings, keybinds, music, volume, clipboard, files, apps, PC usage, Steam, reminders, tray, installer and updater are connected (`src/app.rs`, `src/win/`). Checked under Wine: start, hover, click, Alt+N, maximise and restore, installing, a second start and uninstalling. Everything else still needs real Windows.
- **Keybinds:** changeable, resettable and switchable. A switched-off shortcut was checked under Wine to do nothing.
