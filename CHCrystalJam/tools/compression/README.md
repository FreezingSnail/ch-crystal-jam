# Handheld pack experiment

Run from CHCrystalJam. All builds are disposable size probes under build/.
Do not flash them. The historical 300-record probes retain the 42-slot menu.
For the actual 250-slot firmware size test run `node tst/campaign250.js --firmware`.
The production timing row exercises that staged 250-slot pack.
No gameplay, live pack, exporter or puzzle generation files are written.

```sh
# Optional additional sample used for the numbers below
mkdir -p build
cargo run --locked --release --manifest-path tools/puzzles/Cargo.toml --bin puzzles -- super-expert --seed 2026 --count 12 --max-attempts 30000 > build/super-expert.js
node tools/compression/bench.js build/super-expert.js --firmware
node tools/compression/bench.js build/super-expert.js --stress --firmware
sh tools/compression/timing.sh
```

Omit the JS argument to use only the checked-in boards. Supply trusted generated
JS only. Omit --firmware to run just the host tests. The timing script needs the
stress headers, the CHGame RISC-V compiler and an existing emulator build.
Set RISCV_PREFIX (ending in a dash) and EMULATOR_DIR if the defaults differ.

## Historical measurements before the 250-slot firmware changes

The sample has 42 campaign boards and 24 distinct additional boards after
deduplication. The estimate keeps all 42 and prices 258 additions at the mean
additional size. No solver data or solution routes are included. The first three
numeric columns are pack bytes. Linked sizes include the original 42 boards,
their existing menu metadata, the matching decoder and the rest of the sketch.

| Format | First 42 | Mean extra | Estimated 300 | Rev0 binary | Rev1 binary |
|---|---:|---:|---:|---:|---:|
| Current layout and legacy bit widths | 1505 | 32.17 | 9804 | 43352 | 43388 |
| Four-bit exception IDs | 1257 | 27.13 | 8256 | 42956 | 42992 |
| Short static prefix | 1181 | 26.00 | 7889 | 42904 | 42940 |
| Interleaved terrain bitmap | 1287 | 30.88 | 9253 | — | — |
| Short or bitmap per board | 1181 | 26.00 | 7889 | 42948 | 42984 |
| Short or swapped terrain codes | 1149 | 26.00 | 7857 | 42908 | 42944 |

Short uses 0 for basalt, 10 for stone, five bits for dirt, ruby, emerald
and amethyst, and six for the remaining symbols. Records use a payload length
byte and a byte with one mode bit, three shape bits and four energy bits.
A lookup walks prior lengths. The six supported dimensions range from 9×8 to
13×10, with energy 1–15. New dimensions or higher energy need a format extension.
The legacy size model extends existing code lengths to new gems. Production
firmware does not yet accept those IDs.

The bitmap never won. Swapping the most frequent terrain code saved 32 bytes
on 11 boards but cost 36 additional linked bytes. Two other size-only screens
used the spare six-bit prefix codes for four shared phrases or run markers
with four-bit lengths. Their projected 300-record costs were 8140 and 8210
bytes before decoder and table overhead. Only the five candidate formats
in the table went through host C++ decode checks.

## Capacity limits

The stress pack cycles the 24 samples in input order to fill slots 42–299.
All 300 records round-tripped on the host. The actual short pack occupied
7875 bytes. Rev0 linked at 49596 bytes and Rev1 at 49632, leaving 836 and
800 bytes under the 50432-byte save-safe ceiling. Static RAM stayed at
17336 and 17328 bytes respectively. The stress build links the full pack but
keeps only the original 42 slots exposed. It measures storage, not playability.

Rev1 has 7492 bytes after the first 42 boards. At 26 bytes each, total capacity
is 330 with implicit ordering, 309 with two extra bytes per board or 291 with
four. These ceilings assume no other firmware growth. The stress build would
have only 284 bytes left with two extra bytes per new menu entry. A 2 KiB code
reserve and two bytes per entry would reduce the estimate to 236 boards.
Budget separately for the larger save format, widened indices, additional
mechanics, UI and any change to the size distribution.

The freestanding timing harness uses the local 48 MHz emulator core with a
fresh reset per slot. The short decoder averaged 459 µs and peaked at 699 µs
over 300 records. The original 42-record decoder averaged 248 µs and peaked
at 317 µs. This includes record lookup but excludes rendering, normal game
interrupts and replaying cuts on undo. No hardware timings were taken.
