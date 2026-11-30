#!/bin/sh
# Documentation screenshots (macOS): plays docs/scenes/<name>.js in a dev build of the app and
# writes its pictures to docs/img/<name>/. The app runs under its own identifier, so the
# installed app's settings and recovery files are not touched; the window may stay behind others.
#
#   scripts/docs-shots.sh                  every scene (but those marked `// by name only`)
#   scripts/docs-shots.sh first-circuit    one scene
#   scripts/docs-shots.sh ../site/docs/scenes/x.js   a scene of another site: its pictures in
#                                          that site's docs/img/x/ (its scenes folder served to the app)
#
# Needs what `pnpm tauri dev` needs, and the ngspice library (NGSPICE_LIB, else the one
# scripts/macos-release.sh builds); pngquant, if there, makes the pictures smaller:
#   nix shell nixpkgs#cargo nixpkgs#rustc nixpkgs#pnpm nixpkgs#pngquant -c scripts/docs-shots.sh
set -eu
start=$PWD
cd "$(dirname "$0")/.."
: "${NGSPICE_LIB:=$PWD/src-tauri/target/ngspice-macos/out/opt/nomospice-ngspice/lib/libngspice.0.dylib}"
export NGSPICE_LIB
# (commits a scene makes: not the author's own name in the pictures)
export GIT_AUTHOR_NAME="fabelica docs" GIT_AUTHOR_EMAIL="docs@fabelica.invalid" GIT_COMMITTER_NAME="fabelica docs" GIT_COMMITTER_EMAIL="docs@fabelica.invalid"
# (every scene but those that need a setup of their own, a PLC: a line `// by name only` in them)
[ $# -gt 0 ] || set -- $(for f in docs/scenes/*.js; do grep -q '^// by name only' "$f" || basename "$f" .js; done)
work=$(mktemp -d)
# (a port of its own: an app under development beside it keeps running)
port=${FABELICA_SCENE_PORT:-1429}
k=0
app= dog=
# (interrupted: the scene's app and its watchdog end too, each a process group of its own)
trap 'for g in $app $dog; do kill -- -$g 2>/dev/null || true; done; rm -rf "$work"' EXIT
trap 'exit 130' INT TERM
data="$HOME/Library/Application Support/de.nomospice.docs"
for n in "$@"; do
  k=$((k + 1))
  case $n in
    */*) # (a scene file: absolute, without .js, for the app; the pictures beside its scenes folder)
      case $n in /*) ;; *) n=$start/$n ;; esac
      file=$(cd "$(dirname "$n")" && pwd -P)/$(basename "$n" .js) # (-P: vite serves the real path)
      n=$(basename "$file")
      # (in a scenes folder, else its pictures folder would be anywhere)
      [ "$(basename "$(dirname "$file")")" = scenes ] && [ -f "$file.js" ] || { echo "not a scene in a scenes folder: $file.js" >&2; exit 1; }
      img=$(dirname "$(dirname "$file")")/img ;;
    *) file=$n; img=$PWD/docs/img ;;
  esac
  rm -rf "$img/$n"
  rm -f "$data"/recovery-* # (a scene ends with its schematic unsaved: no restore question next time)
  echo "scene $n"
  # (a process group of its own: pnpm, cargo and the app end together)
  set -m
  log=$work/$k-$n.log # (numbered: two sites' scenes may share a name)
  # (the examples' APC files in its work folder, beside an example the scene saves there)
  mkdir -p "$work/$k-$n" && cp examples/*.apc "$work/$k-$n/"
  # (its own port: a `pnpm tauri dev` of one's own may hold 1420; vite reads NOMOSPICE_PORT)
  # (a library store of its own: a scene installs none into the user's, and shows none of theirs)
  FABELICA_LIBRARIES=$work/$k-$n-libraries \
  NOMOSPICE_SCENES=$file NOMOSPICE_SHOTS=$img NOMOSPICE_SCENE_WORK=$work/$k-$n NOMOSPICE_PORT=$port \
    pnpm tauri dev --config "{\"identifier\":\"de.nomospice.docs\",\"build\":{\"devUrl\":\"http://localhost:$port\"}}" >"$log" 2>&1 &
  app=$!
  # (a scene stuck, say on a native dialog it cannot answer: ended after 10 minutes, or
  # FABELICA_SCENE_LIMIT s for a scene that runs longer; a group of its own too, so its sleep ends with it)
  ( sleep "${FABELICA_SCENE_LIMIT:-600}"; echo "scene $n: timed out" >>"$log"; kill -- -$app ) 2>/dev/null &
  dog=$!
  set +m
  ok=0; wait $app || ok=$?
  kill -- -$dog 2>/dev/null || true # (gone already when it fired)
  wait $dog 2>/dev/null || true # (reaped quietly; killed, it returns 143)
  app= dog= # (gone: their ids may be another process's by the end)
  # (a scene that failed, a picture not taken among it: the app exits 1 and says `scene: failed: …`;
  # the line is looked for too, whatever `tauri dev` makes of the exit code)
  if [ $ok -ne 0 ] || grep -q "^scene: failed" "$log"; then
    echo "scene $n failed:" >&2
    grep -A4 -E "^scene(:| [^ ]+: timed out)" "$log" >&2 || tail -20 "$log" >&2
    if [ -f "$img/$n/ERROR.png" ]; then echo "the window then: $img/$n/ERROR.png" >&2; fi
    exit 1
  fi
  ls "$img/$n"/*.png >/dev/null 2>&1 || { echo "scene $n took no pictures" >&2; exit 1; }
  # (what the scene said, scene_log: a measurement it took, say)
  grep "^scene: " "$log" || true
  # (a palette per picture: a quarter of the size, no visible difference; pngquant if there is one)
  if command -v pngquant >/dev/null; then pngquant --quality=80-95 --skip-if-larger --force --ext .png "$img/$n"/*.png || true; fi
  ls "$img/$n"
done
