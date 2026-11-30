#!/bin/sh
# Where the Modelica compiler's time goes (macOS): one of its ways run in a loop by the test
# `loops_a_way_of_the_compiler_to_be_sampled`, sampled from the loop's start, the call tree printed.
#
#   scripts/profile.sh check 8                      a check after an edit, eight times
#   scripts/profile.sh fresh 3 FiltrationStation    a compile in a session of its own
#   scripts/profile.sh run 5 LevelControl 4 flatten the tree below the frame named so, from 4 %
#
# Needs cargo and llvm-cxxfilt (for the names):
#   nix shell nixpkgs#cargo nixpkgs#rustc nixpkgs#llvm -c scripts/profile.sh check 8
set -eu
cd "$(dirname "$0")/../src-tauri"
how=${1:?fresh, check or run}; n=${2:-5}; model=${3:-LevelControl}; min=${4:-3}; root=${5:-loops_a_way_of_the_compiler}
# (the test binary, built if it is not: the newest file there may be the app's own)
bin=$(cargo test --release --bin fabelica --no-run 2>&1 | sed -n 's/.*Executable.*(\(.*\))$/\1/p')
[ -x "$bin" ] || { echo "no test binary: cargo test --release --bin fabelica --no-run" >&2; exit 1; }
out=$(mktemp -d)
: "${NGSPICE_LIB:=/Applications/fabelica.app/Contents/Frameworks/libngspice.dylib}"
PROF=$how PROF_N=$n PROF_MODEL=$model NGSPICE_LIB=$NGSPICE_LIB "$bin" --ignored --nocapture loops_a_way_of_the_compiler > /dev/null 2> "$out/err" &
while ! grep -q LOOP "$out/err" 2>/dev/null; do /bin/sleep 0.1; done
sample "$(basename "$bin")" 120 1 -mayDie -file "$out/sample" > /dev/null 2>&1 || true
wait
grep -E "^  " "$out/err" | cut -c1-100
python3 ../scripts/profile-tree.py "$out/sample" "$min" "$root" | grep -v -E "__psynch_cvwait|semaphore_timedwait_trap"
echo "(the sample: $out/sample)"
