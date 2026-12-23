#!/bin/sh
# The MCU blocks' RP2350 emulator (src-tauri/src/modelica/mcu_block.rs): rp2350js at the commit
# below with fabelica's fixes (scripts/rp2350js.patch: the double coprocessor, the FPU and its
# lazy context, Thumb-2 gaps, PWM, ADC, the QSPI flash, DMA, the Pico 2 W's CYW43, I2C after a
# NACK, SysTick's address), built and bundled into the one file the app carries, src-tauri/src/modelica/rp2350js.cjs.
# Run it after changing the patch (needs git, node and npm):
#   scripts/rp2350js.sh
# The workflow mcu-check (.github/workflows/mcu-check.yml, started by hand: before a release, after
# a change to the patch or to the versions pinned) checks that the bundle is what this makes.
set -eu
REV=a5c0dd9a92ba68eba0d14eec72cdeaca6e1dcbec
root=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
git clone -q https://github.com/c1570/rp2350js "$tmp/rp2350js"
cd "$tmp/rp2350js"
git checkout -q "$REV"
git apply "$root/scripts/rp2350js.patch"
npm ci --ignore-scripts --no-audit --no-fund --loglevel=error
npx tsc
npx esbuild dist/cjs/index.js --bundle --platform=node --format=cjs --log-level=warning \
  --banner:js="// rp2350js $REV (github.com/c1570/rp2350js, MIT: Uri Shaked, c1570) with scripts/rp2350js.patch, and uf2 (github.com/wokwi/uf2, MIT), bundled by scripts/rp2350js.sh: not to be edited" \
  --outfile="$root/src-tauri/src/modelica/rp2350js.cjs"
