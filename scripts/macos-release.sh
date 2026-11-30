#!/bin/sh
# macOS release: Apple Silicon app with its own ngspice, the manual, a disk image and the in-app
# updater's archive, in src-tauri/target/release/bundle/release/.
#
# As the build workflow runs it, and as anyone can: signed ad hoc (no certificate, no notarization;
# macOS asks before it opens an app it cannot check: docs/install.md says how to open it):
#   SKIP_CORPUS=1 scripts/macos-release.sh
# With a "Developer ID Application" certificate in the keychain and an App Store Connect API key:
# signed with it (hardened runtime), notarized and stapled:
#   NOTARY_KEY=~/.appstoreconnect/private_keys/ApiKey_XXXX.p8 NOTARY_KEY_ID=XXXX [NOTARY_ISSUER=…] scripts/macos-release.sh
set -eu
cd "$(dirname "$0")/.."
if [ -n "${NOTARY_KEY:-}" ]; then
  : "${NOTARY_KEY_ID:?}"
  ID=$(security find-identity -v -p codesigning | grep -o '"Developer ID Application: [^"]*"' | head -1 | tr -d '"')
  [ -n "$ID" ] || { echo "no Developer ID Application certificate" >&2; exit 1; }
  STAMP=--timestamp RUNTIME="--options runtime"
else
  # (no hardened runtime ad hoc: it lets the app load only libraries of its own team, and an ad hoc
  # signature has none, so it refused the app's own libngspice; it is for notarizing, which needs a certificate)
  ID=- STAMP= RUNTIME=
fi
VERSION=$(node -p "require('./src-tauri/tauri.conf.json').version")
# the commit this build is made from, noted now (a commit or checkout during the build must not count)
FROM=$(git rev-parse HEAD)
[ -z "$(git status --porcelain)" ] || FROM="$FROM-dirty"
NGV=47
NG=$PWD/src-tauri/target/ngspice-macos
NGLIB=$NG/out/opt/nomospice-ngspice/lib
notarize() { xcrun notarytool submit "$1" --key "$NOTARY_KEY" --key-id "$NOTARY_KEY_ID" ${NOTARY_ISSUER:+--issuer "$NOTARY_ISSUER"} --wait; }

# 1. ngspice for macOS 11+ (Homebrew's only runs on the macOS it was built for). The prefix does not
#    exist on users' machines, so ngspice finds no foreign spinit/code models; the app loads its own.
if [ ! -f "$NGLIB/libngspice.0.dylib" ]; then
  mkdir -p "$NG/src"
  curl -fsSL -A Wget -o "$NG/src/ngspice-$NGV.tar.gz" "https://downloads.sourceforge.net/project/ngspice/ng-spice-rework/$NGV/ngspice-$NGV.tar.gz"
  tar -xzf "$NG/src/ngspice-$NGV.tar.gz" -C "$NG/src"
  (cd "$NG/src/ngspice-$NGV" && make distclean >/dev/null 2>&1 || true
   MACOSX_DEPLOYMENT_TARGET=11.0 ./configure --with-ngshared --enable-cider --disable-openmp --disable-debug --prefix=/opt/nomospice-ngspice
   make -j8 && make install DESTDIR="$NG/out")
fi

# 2. the app; ngspice goes into Contents/Frameworks (searched first), code models into Frameworks/ngspice
#    (rumoca's cache of the parsed libraries keyed by rumoca's revision, not by this build: an
#    update of fabelica alone finds the one the last version wrote, instead of a minute's parsing)
RUMOCA_CACHE_KEY=$(grep -o 'rumoca?branch=nomosim#[0-9a-f]*' src-tauri/Cargo.lock | head -1 | cut -d'#' -f2)
[ -n "$RUMOCA_CACHE_KEY" ] || { echo "no rumoca revision in Cargo.lock" >&2; exit 1; }
export RUMOCA_CACHE_KEY
pnpm tauri build --bundles app
APP=src-tauri/target/release/bundle/macos/fabelica.app
mkdir -p "$APP/Contents/Frameworks/ngspice"
cp "$NGLIB/libngspice.0.dylib" "$APP/Contents/Frameworks/libngspice.dylib"
cp "$NGLIB"/ngspice/*.cm "$APP/Contents/Frameworks/ngspice/"
# the corpus: every example runs as its reference has it, by the program just built, three times
# alike (a model that runs differently from one time to the next has a compiler's fault in it);
# the course's models the same, where they are beside this repository. A release with a difference:
# look at it, record it anew if it is meant; SKIP_CORPUS=1 releases all the same.
if [ -z "${SKIP_CORPUS:-}" ]; then
  NGSPICE_LIB="$NGLIB/libngspice.0.dylib" python3 scripts/corpus.py check --repeat 3 \
    || { echo "the corpus differs: see above (scripts/corpus.py)" >&2; exit 1; }
  # (the course: the PLT lecture beside this repository, github.com/Fab21-Hochschule-Dusseldorf/plt-lecture-fabelica; its models in their package)
  COURSE=${COURSE:-$PWD/../plt-lecture-fabelica}
  COURSE_MODELS=$COURSE/modelica/lectures/HSD/EI/PLT/Examples
  [ ! -d "$COURSE/corpus" ] || NGSPICE_LIB="$NGLIB/libngspice.0.dylib" python3 scripts/corpus.py check --repeat 3 --models "$COURSE_MODELS" --ref "$COURSE/corpus" \
    || { echo "the course's models differ: see above (scripts/corpus.py check --models $COURSE_MODELS --ref $COURSE/corpus)" >&2; exit 1; }
fi
# the manual, offline (Help > fabelica Manual opens it from here)
[ -x .venv/bin/mkdocs ] || { python3 -m venv .venv && .venv/bin/pip install -q -r requirements-docs.txt; }
.venv/bin/mkdocs build --strict -q -d "$PWD/$APP/Contents/Resources/manual"

# 3. sign inside-out (ad hoc without a certificate: an Apple Silicon Mac runs nothing unsigned);
#    with one, notarize the app and staple it (works offline once copied out of the image)
for f in "$APP"/Contents/Frameworks/ngspice/*.cm "$APP/Contents/Frameworks/libngspice.dylib"; do
  codesign --force $STAMP $RUNTIME --sign "$ID" "$f"
done
# (the app with its entitlement: rumoca's compiled models run from memory made executable)
codesign --force $STAMP $RUNTIME --entitlements src-tauri/Entitlements.plist --sign "$ID" "$APP"
OUT=src-tauri/target/release/bundle/release && rm -rf "$OUT" && mkdir -p "$OUT"
if [ "$ID" != - ]; then
  ditto -c -k --keepParent "$APP" "$OUT/app.zip" && notarize "$OUT/app.zip" && rm "$OUT/app.zip"
  xcrun stapler staple "$APP"
fi

# 4. disk image with an Applications link (with a certificate: signed, notarized, stapled)
STAGE=$(mktemp -d) && cp -R "$APP" "$STAGE/" && ln -s /Applications "$STAGE/Applications"
DMG=$OUT/fabelica_${VERSION}_aarch64.dmg
hdiutil create -quiet -volname fabelica -srcfolder "$STAGE" -ov -format UDZO "$DMG" && rm -rf "$STAGE"
if [ "$ID" != - ]; then
  codesign --force --timestamp --sign "$ID" "$DMG"
  notarize "$DMG"
  xcrun stapler staple "$DMG"
  spctl -a -t open --context context:primary-signature -v "$DMG"
fi

# 5. the in-app updater's archive of the app, with the updater's signature where its key is here
#    (scripts/publish-release.sh uploads it, and signs what a build elsewhere left unsigned)
COPYFILE_DISABLE=1 tar -czf "$OUT/fabelica_${VERSION}_aarch64.app.tar.gz" -C "$(dirname "$APP")" fabelica.app
[ ! -f "${UPDATER_KEY:-$HOME/.tauri/nomospice-updater.key}" ] || scripts/sign-update.sh "$OUT/fabelica_${VERSION}_aarch64.app.tar.gz"
echo "$FROM" > "$OUT/built-from" # publish-release.sh checks the release is this commit
echo "$DMG"
