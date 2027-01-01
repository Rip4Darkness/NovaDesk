# Nova Desk releasing

Open this only when shipping. The Rust app is one file that installs itself to `Documents/nova-desk` when it is run from anywhere else.

- The updater looks for a release asset named `NovaDesk-Setup.exe` and only installs it if it matches the SHA-256 that GitHub reports for it.
- `--install`, `--uninstall` and `--quiet` do what they say. Installing or removing first asks a running copy to close.
- It has not been tested on real Windows yet, so there is nothing to release from this branch.

- `.github/workflows` still builds the old C# app when a `vX.Y.Z` tag is pushed. Do not push a tag until that workflow builds the Rust app.
- Only the owner decides when to release.

## Release log

None for the Rust app.
