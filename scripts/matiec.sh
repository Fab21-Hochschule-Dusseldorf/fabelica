#!/bin/sh
# matiec.sh DIR: matiec's iec2c (github.com/beremiz/matiec: IEC 61131-3 Structured Text to C), built at
# the revision LoLa pins, into DIR (DIR/iec2c, DIR/lib): an independent compiler that checks the
# Structured Text fabelica exports (`FABELICA_IEC2C=DIR cargo test --release`). Not shipped: a tool of
# the tests. Needs git, autoconf, automake, flex, bison and a C++ compiler; on a Mac:
#   nix shell nixpkgs#autoconf nixpkgs#automake nixpkgs#flex nixpkgs#bison -c scripts/matiec.sh ~/.cache/fabelica-matiec
# DIR is cloned where it is not there; a matiec checkout without changes of its own is brought to the
# revision in place; anything else is left alone. Nothing is deleted.
set -eu
DIR=${1:?the folder to build matiec in}
REV=7949c0bda1787de9c7cacaa4876ede49f85262dd
[ -x "$DIR/iec2c" ] && [ "$(git -C "$DIR" rev-parse HEAD 2>/dev/null)" = "$REV" ] && exit 0
if [ ! -e "$DIR" ]; then
  git clone -q https://github.com/beremiz/matiec.git "$DIR"
elif [ -d "$DIR/.git" ] && git -C "$DIR" remote get-url origin 2>/dev/null | grep -q 'beremiz/matiec' && [ -z "$(git -C "$DIR" status --porcelain --untracked-files=no)" ]; then
  git -C "$DIR" fetch -q origin
else
  echo "matiec.sh: $DIR is there and no matiec checkout without changes of its own: left alone, give a new folder" >&2
  exit 1
fi
cd "$DIR"
git checkout -q "$REV"
{ autoreconf -i && ./configure && make -j4; } > build.log 2>&1 || { tail -40 build.log >&2; exit 1; }
test -x iec2c && test -f lib/ieclib.txt
echo "matiec $REV in $DIR"
