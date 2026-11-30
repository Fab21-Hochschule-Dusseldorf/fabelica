#!/bin/sh
# The Windows installers (x64) of the current commit, built on a Windows machine reached by ssh and
# fetched back beside the macOS release (src-tauri/target/release/bundle/release/), where
# scripts/publish-release.sh takes them from:
#   WIN_HOST=proto@10.211.55.3 scripts/windows-release.sh         (WIN_TEST=1: the Rust tests there first)
# The machine (a Windows 11, x64 or ARM64: an ARM one cross-compiles and runs x64 emulated) needs, by winget:
#   Git.Git 7zip.7zip OpenJS.NodeJS.LTS (and `npm install -g pnpm@10`) Kitware.CMake Python.Python.3.12
#   Rustlang.Rustup (`rustup target add x86_64-pc-windows-msvc`)
#   Microsoft.VisualStudio.2022.BuildTools with the workload VCTools, the x64 and (on ARM) ARM64 tools, a Windows SDK
# The source goes there as an archive of HEAD, to C:\b\fabelica: no credentials on that machine; its
# target and node_modules stay between builds (a first build takes half an hour, a later one minutes).
# The installers are not signed with a Windows certificate (SmartScreen warns); the updater's
# signature is publish-release.sh's.
set -eu
cd "$(dirname "$0")/.."
: "${WIN_HOST:?the Windows machine: user@host}"
[ -z "$(git status --porcelain)" ] || { echo "the tree has changes: commit first, the build is of HEAD" >&2; exit 1; }
VERSION=$(node -p "require('./src-tauri/tauri.conf.json').version")
SHA=$(git rev-parse HEAD)
OUT=src-tauri/target/release/bundle/release
KEY=$(grep -o 'rumoca?branch=nomosim#[0-9a-f]*' src-tauri/Cargo.lock | head -1 | cut -d'#' -f2)
[ -n "$KEY" ] || { echo "no rumoca revision in Cargo.lock" >&2; exit 1; }
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
git archive --format=tar.gz -o "$TMP/fabelica-src.tar.gz" HEAD
# the manual, offline (Help > fabelica Manual), built here as for the macOS app
[ -x .venv/bin/mkdocs ] || { python3 -m venv .venv && .venv/bin/pip install -q -r requirements-docs.txt; }
.venv/bin/mkdocs build --strict -q -d "$TMP/manual"
tar -czf "$TMP/fabelica-manual.tar.gz" -C "$TMP" manual
SSH="ssh -o BatchMode=yes -o ServerAliveInterval=30 $WIN_HOST"
$SSH "if not exist C:\\b mkdir C:\\b"
scp -q -o BatchMode=yes "$TMP/fabelica-src.tar.gz" "$TMP/fabelica-manual.tar.gz" scripts/windows/setup.ps1 scripts/windows/build.cmd "$WIN_HOST:C:/b/"
$SSH "powershell -NoProfile -ExecutionPolicy Bypass -File C:\\b\\setup.ps1"
$SSH "C:\\b\\build.cmd $KEY ${WIN_TEST:+test}"
B="C:/b/fabelica/src-tauri/target/x86_64-pc-windows-msvc/release/bundle"
mkdir -p "$OUT"
scp -q -o BatchMode=yes "$WIN_HOST:$B/nsis/fabelica_${VERSION}_x64-setup.exe" "$WIN_HOST:$B/msi/fabelica_${VERSION}_x64_en-US.msi" "$OUT/"
echo "$SHA" > "$OUT/built-from-windows"
ls -l "$OUT/fabelica_${VERSION}_x64-setup.exe" "$OUT/fabelica_${VERSION}_x64_en-US.msi"
