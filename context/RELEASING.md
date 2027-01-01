# Nova Desk releasing

Open this only when shipping. The Rust app is one file that installs itself to `Documents/nova-desk` when it is run from anywhere else.

Names follow Jarvis:

- **Release:** push `release/vX.Y.Z`. `release.yml` publishes tag `vX.Y.Z`, titled by the first line of `release-notes/vX.Y.Z.md`, and moves `main` to it. Set the same version in `Cargo.toml` first and run `cargo test` so `Cargo.lock` follows.
- **Beta:** push `dev/vX.Y.Z`. `beta.yml` replaces the rolling prerelease `vX.Y.Z-beta`. Builds are numbered from the release before it, such as `v1.0.0.012`, or from `v0.9.0` until there is one.
- **Files:** `NovaDesk-Setup-vX.Y.Z.exe` installs that version. `NovaDesk-Setup.exe`, on releases only, is the same program. Because its name has no version, it fetches the newest one. Its link never changes: `https://github.com/Rip4Darkness/NovaDesk/releases/latest/download/NovaDesk-Setup.exe`.
- Running any installer again never adds a second copy. It updates the one in `Documents/nova-desk`, or just opens it when there is nothing newer.
- The updater reads the version from the file's name, and only installs a file that matches the SHA-256 GitHub reports for it.
- `--install`, `--uninstall` and `--quiet` do what they say. Installing or removing first asks a running copy to close.
- The repository must stay public, or other people's copies can't see updates.
- `.github/workflows/check.yml` runs the tests on Windows and Linux for every pull request.
- Only the owner decides when to release.

## Release log

None for the Rust app.
