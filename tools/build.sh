#!/usr/bin/env bash
# Builds the installer from the last commit, numbered like the betas: 0.9.0.021, or 1.0.0.003 after v1.0.0.
# It builds in a copy of its own, so changes that aren't committed can't slip in.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
out=${1:-dist}
mkdir -p "$out"
if base=$(git describe --tags --abbrev=0 --match 'v[0-9]*' --exclude '*-*' HEAD 2>/dev/null); then range="$base..HEAD"; else base=v0.9.0 range=HEAD; fi
version=$(printf '%s.%03d' "${base#v}" "$(git rev-list --count "$range")")
copy=target/release-source
[ -e "$copy/.git" ] || git worktree add --detach "$copy" HEAD
git -C "$copy" checkout -q --detach "$(git rev-parse HEAD)"
(cd "$copy" && NOVA_VERSION=$version CARGO_TARGET_DIR="$PWD/../release-build" cargo build --locked --release --target x86_64-pc-windows-gnu)
cp target/release-build/x86_64-pc-windows-gnu/release/nova-desk.exe "$out/NovaDesk-Setup-v$version.exe"
echo "$out/NovaDesk-Setup-v$version.exe"
