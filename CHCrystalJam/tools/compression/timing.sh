#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."
emu=${EMULATOR_DIR:-../../emulator}
prefix=${RISCV_PREFIX:-$(echo "$HOME"/Library/Arduino15/packages/CHGame/tools/riscv-none-embed-gcc/*/bin/riscv-none-embed-g++ | sed 's/g++$//')}
out=build/compression-stress
cc -O2 -I"$emu/src" tools/compression/cycles.c "$emu/build/libchgame_core.a" -lm -o "$out/cycles"
node tst/campaign250.js
for mode in production prefix short mixed adaptive; do
    folder="$out/$mode"
    count=300
    if [ "$mode" = production ]; then folder=build/campaign250/CHCrystalJam/src; count=250; fi
    "${prefix}g++" -Os -march=rv32imac -mabi=ilp32 -std=c++17 -nostdlib -msmall-data-limit=0 -Wl,--no-relax,-Ttext=0x3000 \
        -I"$folder" -DCOUNT="$count" tools/compression/timing.cpp -o "$out/$mode.elf"
    "${prefix}objcopy" -O binary "$out/$mode.elf" "$out/$mode.bin"
    echo "$mode ($count boards)"
    "$out/cycles" "$out/$mode.bin" "$count"
done
