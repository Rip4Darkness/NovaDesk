# Nova Desk cross-agent handoff

What gets lost between sessions: intent, decisions, checks and the next step.

## Session log

Add new entries directly below this template.

```markdown
### YYYY-MM-DD · Agent · Task

- Branch and status (complete, in progress, or blocked)
- Changes and key files
- Decisions and context needed to resume
- Checks and results, including checks still pending
- Next action or blocker
```

### 2027-01-01 · Claude (cloud) · Lyrics, Custom look

- Branch `claude/project-thread-s8synq`, in progress and pushed.
- Lyrics in the small notch and on the Music page (`src/lyrics.rs`, `media::words`), and the focus timer in the small notch. The idea came from a video the owner shared of another notch app.
- Windows look has a Custom card in place of "Put back" (`src/looks.rs`, `src/win/looks.rs`). `Job` now always names a look or the person's own settings.
- Checks: `cargo test` passes, pictures of every state, and the Windhawk changes against a made-up registry in Wine. Not checked: real lyrics, because neither LRCLIB nor Windows' media controls can be reached from the cloud.
- Next: copy the owner's own Windhawk settings into Translucent, then confirm lyrics on their PC.

### 2027-01-01 · Claude (cloud) · PC page, blue bar, repository

- Branch `claude/project-thread-s8synq`, pull request open against `main`.
- The repository moved to `Rip4Darkness/NovaDesk` and stays public. The old C# app is removed, the README is new, and GitHub builds the Rust app on a tag.
- New PC page with graphics card and video memory. Fixed the selector pill. The notch's window is now bare from the moment it is made, which should end the blue bar.
- Right-click choices for the timer, to-dos, files and apps, files that stay, recent apps from Windows' own list, a shorter mixer, and "Open on hover".
- Next: confirm on the owner's PC that dragging files out, recent apps and the mixer work, the blue bar is gone, the graphics numbers match Task Manager, measure idle use, then blur behind the notch and Discord calls.

### 2026-12-31 · Claude (cloud) · Windows side, window header, keybind switches, call circles

- Branch `claude/project-thread-s8synq`, in progress and pushed.
- The interface now runs on live Windows data (`src/app.rs`, `src/win/`). New: own window header, changeable keybinds with a switch each, status circles on call faces, installer and uninstaller.
- First run on a real PC: the app started, but Windhawk blurred the notch's whole window. Fixed since, and waiting for a check. The Windows look section was added after that run.
- Discord calls are not connected. That needs the owner to create a Discord application for its client ID.
- Checks: 14 tests pass on Linux. Under Wine, see ARCHIVE. Under Wine the app used about 60% of a core while idle, in the event loop rather than in drawing or our own timer. Measure this on real Windows before anything else.
- In Wine, maximise only works inside a virtual desktop (`wine explorer /desktop=...`), and there it covers the taskbar. Check the taskbar on real Windows.
- Next: confirm the fix on that PC, then check the Liquid Glass theme there, including the blur behind the app window.

### 2026-12-31 · Claude (cloud) · Rust rebuild started

- Branch `claude/project-thread-s8synq`, in progress.
- The whole interface is written in Slint and draws with made-up data. The logic behind it is being written.
- The owner asked for: Spotify-style music controls, green and red switches like Jarvis, the Jarvis tile only while Jarvis is running, and this folder structure.
- Checks: pictures of every page on Linux. Nothing has run on real Windows yet.
- Next: the Windows side (overlay, settings, live data), then a build on real Windows.
