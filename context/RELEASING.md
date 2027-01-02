# Nova Desk releasing

Open this only when shipping. The Rust app is one file that installs itself to `Documents/Nova-Desk` when it is run from anywhere else. That is always `%USERPROFILE%\Documents`, beside Jarvis, and never the Documents folder Windows reports, which can be in OneDrive (owner, January 1, 2027). A copy an older version left in OneDrive is moved out.

Names follow Jarvis:

- **Release:** push `release/vX.Y.Z`. `release.yml` publishes tag `vX.Y.Z`, titled by the first line of `release-notes/vX.Y.Z.md`, and moves `main` to it. Set the same version in `Cargo.toml` first and run `cargo test` so `Cargo.lock` follows. If the release changes a file in `.github/workflows`, move `main` to the same commit yourself first, because GitHub may not let the workflow's own token do that.
- **Beta:** push to the `beta` branch, when the owner asks. `beta.yml` replaces the one prerelease, tag `beta-build`, and everyone with "Beta builds" on is offered it. Builds are numbered from the newest release, such as `v1.1.0.012`, so `beta` needs at least one commit after it. A new release removes the beta.
- **Features in beta** are in every build but wait for the "Beta builds" switch. Taskbar widgets are one (owner, January 1, 2027).
- **Files:** `NovaDesk-Setup-vX.Y.Z.exe` installs that version. `NovaDesk-Setup.exe`, on releases only, is the same program. Its link never changes: `https://github.com/Rip4Darkness/NovaDesk/releases/latest/download/NovaDesk-Setup.exe`.
- **The installer's window** (`ui/setup.slint`, `src/setup.rs`) shows the version on this PC, the newest one (GitHub's, or its own if that is newer or GitHub can't be reached), and each step while it works. Running it again never adds a second copy.
- **Dev builds are made locally, not on GitHub** (owner, January 1, 2027) (asked for again on January 2: also while betas are on. A push to `beta` comes after the owner has the build, and is only for everyone else): commit, run `tools/build.sh`, test the file, push, and put it straight into `Documents\Nova-Desk` on the owner's PC: copy it there as `Nova Desk.new`, rename the running `Nova Desk.exe` to `Nova Desk.old`, rename `Nova Desk.new` to `Nova Desk.exe`. Windows allows that while it runs. The owner then only presses Restart in the tray menu, as with Jarvis. Never hand over an installer for a dev build. Pushing `dev/` branches starts nothing on GitHub.
- **The owner's PC runs the dev build.** Try things there before a release.
- The updater reads the version from the file's name, and only installs a file that matches the SHA-256 GitHub reports for it.
- `--install` is the installer starting by itself after an update was agreed to, `--setup` opens its window, `--restart` replaces a running copy, `--uninstall` and `--quiet` do what they say. Installing or removing first asks a running copy to close.
- **Downloads repository:** the app looks for updates in `Rip4Darkness/NovaDesk-Downloads`, and versions up to 1.1.1 in this one, so the workflows publish in both. They need the secret `DOWNLOADS_KEY`: a fine-grained key that can only write the contents of that repository. Don't push `beta` or a release before it is there. This repository stays public until nobody uses 1.1.1 or older.
- `.github/workflows/check.yml` runs the tests on Windows and Linux for `main`, or by hand.
- Only the owner decides when to release.

## Release log

- **v1.0.0, January 1, 2027:** the first release of the Rust app. `main` moved from the old C# app to it, and the old one stays on `legacy-nova-desk`.
- **v1.1.0, January 1, 2027:** home page, pop-ups, movable notch, file drop, draggable scrollbars, graphics card fix. Taskbar widgets behind the beta switch. The `beta` branch starts here.
- **v1.1.1, January 2, 2027:** the crash at every start on PCs with a device that won't describe itself, looks in light mode, a crash file. Made from v1.1.0, and merged into `beta` and `dev/v1.0.0`.

## Discord's application

It belongs to a team since January 2, 2027. Discord lets a personal owner connect without being a tester, but not the members of a team: until Discord approves the application, everyone, the owner included, has to be under App Testers in its portal (50 at most). Otherwise Connect ends in `invalid_scope`.
