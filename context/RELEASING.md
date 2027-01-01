# Nova Desk releasing

Open this only when shipping. The Rust app is one file that installs itself to `Documents/Nova-Desk` when it is run from anywhere else. That is always `%USERPROFILE%\Documents`, beside Jarvis, and never the Documents folder Windows reports, which can be in OneDrive (owner, January 1, 2027). A copy an older version left in OneDrive is moved out.

Names follow Jarvis:

- **Release:** push `release/vX.Y.Z`. `release.yml` publishes tag `vX.Y.Z`, titled by the first line of `release-notes/vX.Y.Z.md`, and moves `main` to it. Set the same version in `Cargo.toml` first and run `cargo test` so `Cargo.lock` follows. If the release changes a file in `.github/workflows`, move `main` to the same commit yourself first, because GitHub may not let the workflow's own token do that.
- **Beta:** start `beta.yml` by hand on `dev/vX.Y.Z`, when the owner asks. It replaces the rolling prerelease `vX.Y.Z-beta`. Builds are numbered from the release before it, such as `v1.0.0.012`, or from `v0.9.0` until there is one.
- **Files:** `NovaDesk-Setup-vX.Y.Z.exe` installs that version. `NovaDesk-Setup.exe`, on releases only, is the same program. Its link never changes: `https://github.com/Rip4Darkness/NovaDesk/releases/latest/download/NovaDesk-Setup.exe`.
- **The installer's window** (`ui/setup.slint`, `src/setup.rs`) shows the version on this PC, the newest one (GitHub's, or its own if that is newer or GitHub can't be reached), and each step while it works. Running it again never adds a second copy.
- **Dev builds are made locally, not on GitHub** (owner, January 1, 2027): commit, run `tools/build.sh`, test the file, push, and put it straight into `Documents\Nova-Desk` on the owner's PC: copy it there as `Nova Desk.new`, rename the running `Nova Desk.exe` to `Nova Desk.old`, rename `Nova Desk.new` to `Nova Desk.exe`. Windows allows that while it runs. The owner then only presses Restart in the tray menu, as with Jarvis. Never hand over an installer for a dev build. `beta.yml` and `check.yml` only run when started by hand, or for `main`.
- **The owner's PC runs the dev build.** Try things there before a release.
- The updater reads the version from the file's name, and only installs a file that matches the SHA-256 GitHub reports for it.
- `--install` is the installer starting by itself after an update was agreed to, `--setup` opens its window, `--restart` replaces a running copy, `--uninstall` and `--quiet` do what they say. Installing or removing first asks a running copy to close.
- The repository must stay public, or other people's copies can't see updates.
- `.github/workflows/check.yml` runs the tests on Windows and Linux for `main`, or by hand.
- Only the owner decides when to release.

## Release log

- **v1.0.0, January 1, 2027:** the first release of the Rust app. `main` moved from the old C# app to it, and the old one stays on `legacy-nova-desk`.
