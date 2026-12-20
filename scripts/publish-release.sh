#!/bin/sh
# Publishes release v<version> (tauri.conf.json) for the current commit, which must be pushed: the
# macOS app and the Windows installers, the updater files (.app.tar.gz, setup.exe, their .sig) and
# latest.json, which the app's updater reads from the latest release. The installers are those
# built here from this commit (scripts/macos-release.sh, scripts/windows-release.sh), else those of
# the build workflow's run of this commit; the updater's signatures are made here, where its key is.
#   NOTES_FILE=notes.md scripts/publish-release.sh
#   MAC_ONLY=1 NOTES_FILE=notes.md scripts/publish-release.sh   the macOS app alone
#   REPO=owner/repository …            another repository than the app's own (the updater asks the
#                                     first endpoint of tauri.conf.json)
set -eu
cd "$(dirname "$0")/.."
: "${NOTES_FILE:?release notes in markdown}"
REPO=${REPO:-Fab21-Hochschule-Dusseldorf/fabelica}
VERSION=$(node -p "require('./src-tauri/tauri.conf.json').version")
# (the updater takes the first endpoint that answers, whatever its version: once that repository
# holds a release, a newer one published elsewhere alone is never seen)
FIRST=$(node -p "require('./src-tauri/tauri.conf.json').plugins.updater.endpoints[0].split('/').slice(3, 5).join('/')")
[ "$REPO" = "$FIRST" ] || echo "note: the app's updater asks $FIRST first; this release goes to $REPO (publish there too once $FIRST holds a release)" >&2
TAG=v$VERSION SHA=$(git rev-parse HEAD)
OUT=src-tauri/target/release/bundle/release
DMG=$OUT/fabelica_${VERSION}_aarch64.dmg
MAC=$OUT/fabelica_${VERSION}_aarch64.app.tar.gz
[ "$(git rev-parse "@{u}")" = "$SHA" ] || { echo "push $SHA first" >&2; exit 1; }
[ -z "$(git status --porcelain)" ] || { echo "the tree has changes: a release is of a commit" >&2; exit 1; }
mkdir -p "$OUT"
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
# The build workflow's installers of this commit, where they are not built here: the newest
# completed run of build.yml for it (started by hand: gh workflow run build.yml --ref <branch>),
# its artifact $1 into folder $2. A job uploads its installers when it succeeds, even if another
# platform's job failed.
RUN=
ci() {
  # (not --status completed: with --commit, GitHub then finds no run whose jobs were re-run)
  [ -n "$RUN" ] || RUN=$(gh run list -R $REPO --commit "$SHA" --workflow build.yml --json databaseId,status --jq '[.[] | select(.status == "completed")][0].databaseId')
  [ -n "$RUN" ] && [ "$RUN" != null ] || { echo "no completed run of the build workflow for $SHA (yet): gh workflow run build.yml -R $REPO --ref <branch>" >&2; exit 1; }
  gh run download "$RUN" -R $REPO -n "$1" -D "$2" || { echo "run $RUN has no $1" >&2; exit 1; }
}

# macOS: the app built here from this commit (scripts/macos-release.sh), else the workflow's
if [ "$(cat "$OUT/built-from" 2>/dev/null)" != "$SHA" ] || [ ! -f "$DMG" ] || [ ! -f "$MAC" ]; then
  ci fabelica-macos-latest "$TMP/mac"
  D=$(find "$TMP/mac" -name "fabelica_${VERSION}_aarch64.dmg" | head -1)
  A=$(find "$TMP/mac" -name "fabelica_${VERSION}_aarch64.app.tar.gz" | head -1)
  [ -n "$D" ] && [ -n "$A" ] || { echo "the workflow's run has no $VERSION macOS app" >&2; exit 1; }
  cp "$D" "$DMG" && cp "$A" "$MAC" && rm -f "$MAC.sig"
fi
# (the updater's signature: made here, where its key is)
[ -f "$MAC.sig" ] || scripts/sign-update.sh "$MAC"

# Windows: the installers scripts/windows-release.sh built from this commit, else the workflow's
WIN_FILES=
EXE=$OUT/fabelica_${VERSION}_x64-setup.exe MSI=$OUT/fabelica_${VERSION}_x64_en-US.msi
if [ -z "${MAC_ONLY:-}" ]; then
  if [ "$(cat "$OUT/built-from-windows" 2>/dev/null)" != "$SHA" ] || [ ! -f "$EXE" ] || [ ! -f "$MSI" ]; then
    ci fabelica-windows-latest "$TMP/win"
    E=$(find "$TMP/win" -name "fabelica_${VERSION}_x64-setup.exe" | head -1)
    M=$(find "$TMP/win" -name "fabelica_${VERSION}_x64_*.msi" | head -1)
    [ -n "$E" ] && [ -n "$M" ] || { echo "the workflow's run has no $VERSION Windows installers" >&2; exit 1; }
    MSI=$OUT/$(basename "$M")
    cp "$E" "$EXE" && cp "$M" "$MSI"
  fi
  scripts/sign-update.sh "$EXE"
  scripts/sign-update.sh "$MSI"
  WIN_FILES="$EXE $EXE.sig $MSI $MSI.sig"
fi

# The examples as FMUs (FMI 2 and 3, each with its Windows, Linux and macOS binaries): the
# workflow's, made there on the three platforms; under names without the version, so that
# releases/latest/download/<name> stays their address. Not the release's condition: without them
# (no run of the workflow, or its FMU job failed) it is published without, and says so
FMUS=
if [ -z "${MAC_ONLY:-}" ]; then
  ( ci fabelica-example-fmus "$TMP/fmus" ) || true
  F2=$TMP/fmus/fabelica-example-fmus-fmi2.zip F3=$TMP/fmus/fabelica-example-fmus-fmi3.zip
  if [ -f "$F2" ] && [ -f "$F3" ]; then FMUS="$F2 $F3"; else echo "note: published without the examples as FMUs" >&2; fi
fi

# latest.json: what the updater installs on each platform
URL=https://github.com/$REPO/releases/download/$TAG \
MAC_NAME=$(basename "$MAC") MAC_SIG=$(cat "$MAC.sig") \
EXE_NAME=${WIN_FILES:+$(basename "$EXE")} EXE_SIG=${WIN_FILES:+$(cat "$EXE.sig")} MSI_NAME=${WIN_FILES:+$(basename "$MSI")} MSI_SIG=${WIN_FILES:+$(cat "$MSI.sig")} \
VERSION=$VERSION NOTES=$(cat "$NOTES_FILE") node -e '
  const e = process.env;
  const win = e.EXE_NAME ? {
    // per installer, so an MSI install is not updated by the NSIS setup (and vice versa)
    "windows-x86_64-nsis": { signature: e.EXE_SIG, url: `${e.URL}/${e.EXE_NAME}` },
    "windows-x86_64-msi": { signature: e.MSI_SIG, url: `${e.URL}/${e.MSI_NAME}` },
    "windows-x86_64": { signature: e.EXE_SIG, url: `${e.URL}/${e.EXE_NAME}` },
  } : {};
  console.log(JSON.stringify({ version: e.VERSION, notes: e.NOTES, pub_date: new Date().toISOString(), platforms: {
    "darwin-aarch64": { signature: e.MAC_SIG, url: `${e.URL}/${e.MAC_NAME}` }, ...win,
  } }, null, 2));' > "$OUT/latest.json"

gh release create "$TAG" -R $REPO --target "$SHA" --title "fabelica $VERSION" --notes-file "$NOTES_FILE" \
  "$OUT/fabelica_${VERSION}_aarch64.dmg" "$MAC" "$MAC.sig" $WIN_FILES $FMUS "$OUT/latest.json"
echo "published https://github.com/$REPO/releases/tag/$TAG"
