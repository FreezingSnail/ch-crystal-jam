# Coreward puzzle pipeline

Design proposal for the handheld excavation campaign. The playable reference is
[the nine excavation levels](../../shared/campaign/rules.js). Sliding Drill and Crystal
Cascade are separate experiments.

This document and the [implementation plan](puzzle-implementation.md) describe
proposed work. The existing prototype remains the playtest baseline.

## What ships

Generate campaigns offline. A Rust command-line tool builds a candidate,
solves it, replays the solution and emits a compact level record.
The C++ handheld game reads the reviewed records from flash. Keep search queues, generator code, and
solutions on the desktop. The handheld reads one immutable board at a time.
The initial goal is a review pack of three boards per region. Expand only
after playing the pack and checking whether the intended decisions are fun.

The key design choice is to **solve for minimum energy before assigning the
budget**. A budget is the proven minimum plus a deliberate allowance. Start
with two spare energy for introductions, one for practice and zero for a
challenge. Measure difficulty separately. A long obvious path can be easier
than a short path with a single decisive approach angle.

See [difficulty profiles and larger fields](puzzle-difficulty.md) for the
proposed selection thresholds, exact analysis and camera behaviour.

## Rules contract

A rectangular field up to 18×16, viewed through a 9×8 window, has one start, one exit and at least one crystal. Coordinates
are row-major from the top left. All other cells start filled. Moves are
orthogonal. Entering a tunnel or the exit is free. Entering the exit wins
only after every crystal is gone. A player can still walk at zero energy.

| Symbol | Material | Cost | Result |
| --- | --- | ---: | --- |
| @ | Start | 0 | Initially open |
| > | Exit | 0 | Remains traversable throughout the puzzle |
| d | Dirt | 1 | Clear one cell |
| o | Stone | 2 | Clear one cell |
| + | Basalt | 3 | Clear one cell |
| # | Bedrock | — | Impassable and indestructible |
| s | Sapphire | 1 | Clear the edge-connected blue vein |
| r | Ruby | 1 | Clear a clipped 3×3 square |
| g | Emerald | 1 | Clear a ray in the strike direction up to bedrock or the edge |

Only the first strike costs energy. Newly hit crystals trigger in the same
action, including emeralds reached by a blast. All beams use the original
strike direction. Each tile triggers once. Reactions leave the exit, start
and bedrock intact. The rig moves into the tile it drilled. Rejected actions
do not move the rig or spend energy. A preview and a strike must agree.

Rust and C++ share the board format and replay fixtures. The Rust tool uses
one rules module for generation, search and replay. During the firmware port,
run the same fixtures and every accepted solution through the C++ rules in
native tests. Compare position, energy, cleared cells and win state after
each step. A mismatch blocks release. The firmware build needs no Rust
toolchain or runtime.

## Search and verification

Use uniform-cost search over paid cuts. Flood-fill the open cells reachable
from the rig before expanding a state. Enumerate every strike from that
component, including different approaches to the same target. Keep the
cleared mask and a representative of the reachable component as the state
key. A diagonal blast can leave a disconnected cavity. Treating every
cleared cell as reachable would allow illegal shortcuts.

For a fixed board, two states with that key have the same future options.
Retain the lowest spent energy, keeping the first predecessor on ties.
Order the queue by spent energy then insertion order. Enumerate origins in
row-major order and directions up, right, down, left. The first winning
state removed from the queue proves the minimum. Reconstruct the required
walks with breadth-first search in the same direction order. Replay each
walk, aim and strike from the untouched board. Verify the exact cost, zero
remaining crystals and the final position on the exit.

Distinguish a proven solution, exhausted search and a deterministic search
limit. A limit means unknown. Never ship a candidate on that result. Bound
work by state counts and attempts, independent of machine speed. Never
infer a unique solution from one optimal replay. Swapping independent cuts
and walking different routes can produce many equivalent solutions.

## Generation and selection

Generate each slot independently from a versioned recipe, campaign seed,
region, slot and attempt number. Use an explicitly specified unsigned
32-bit generator with stable seed mixing, integer choices and fixed ordering.
Avoid library distributions, unordered iteration and wall-clock cutoffs.
A rejected candidate must not perturb later slots.

### Reproducibility contract

The identity of a candidate is the tuple (rules version, recipe version,
unsigned 32-bit campaign seed, region ID, zero-based slot, zero-based
attempt). Each tuple owns a fresh random stream. For the first recipe,
mix the seed with the region, slot and attempt using unsigned 32-bit XOR
and multiplication. Freeze the exact constants, draw order, and sample
outputs in the recipe tests before reviewing any pack. Use the same
xorshift32 shifts as the starter firmware (13 left, 17 right, 5 left)
with an explicit nonzero replacement for a zero state. Use Rust `u32`
and explicit wrapping multiplication for identical debug and release
behaviour. Generate bounded
integers by rejection of the incomplete upper range before taking modulo.

The same inputs must produce the same candidates, winners, routes,
serialized bytes and report across clean builds. Exclude timings, host
paths and timestamps from the manifest. If selection is parallelized,
consume results by slot and attempt index. The lowest passing attempt
wins, irrespective of completion order. Check cross-slot duplicates in
canonical region and slot order after independent generation.

### Regional recipes

| Region | Shape to generate | Decision to test |
| --- | --- | --- |
| Sapphire Bay | Separated bending veins with expensive rock between them | Which end opens the cheapest route to the next vein? |
| Ruby Ridge | Linked blast pockets near basalt and bedrock | Which pocket opens a passage around the barrier? |
| Emerald Vault | Offset crystals, lines of rock and beam stops | Which side gives a useful firing angle? |

Validate the layout before search. Reject duplicate boards, including
reflections and half turns. Check that the replay uses the featured
mechanic and clears material beyond the drilled tile. A stronger quality
test is to disable that mechanic and search again within the offered
budget. If a plain route still works, the gimmick may be optional. Flag
those boards for review. Report paid cuts, free steps, reaction sizes,
minimum energy, allowance and search effort alongside each solution.

## Pack and compatibility

For proposed format v1, store width, height and energy as three unsigned
bytes, then four bits per tile, low nibble first in row-major order across
row boundaries. Zero the unused high nibble for odd cell counts. Use codes
0 through 8 in table order. Reject other codes, invalid dimensions, nonzero
padding and budgets outside 1–255. Use wider arithmetic during search.
A record takes 3 + ceil(width × height / 2) bytes. Store a separate
little-endian u16 offset table with a final end offset relative to the
record area. Check bounds and exact record lengths before decoding.

| Field | Record | Cleared mask in bytes on device |
| --- | ---: | ---: |
| 9×8 | 39 | 9 |
| 12×10 | 63 | 15 |
| 18×16 | 147 | 36 |

Six small and three medium boards take 423 bytes plus 20 for offsets.
Ninety maximum boards take 13,230 bytes plus 182 for offsets. Names and
other metadata are extra. Keep immutable records in flash. A 288-cell
board needs indices wider than one byte. Budget separately for reaction
work space, preview, undo and camera state. Measure peak RAM on device.
At the current two-page save limit the
whole firmware image must fit in 50,432 bytes. A solved-level bitset for
90 boards uses 12 of the 244 available save bytes.

Keep a desktop manifest with the recipe and rules versions, seeds, board
IDs, readable rows, energy analysis and replay. Freeze shipped board IDs.
Changing board ordering or replacing a puzzle requires an explicit save
mapping or a new campaign version. Do not silently award completion for a
different board.

## Acceptance evidence

The first reference set is the nine demo excavations. Preserve the demo
and capture the fixtures as language-neutral test data. Check each known winning route,
including runs that spend their last energy before reaching the exit.
For small fixtures compare minimum costs with an independent exhaustive
search over individual steps. Include blocked exits, disconnected pockets,
multi-crystal blasts, beam direction, row boundaries and search cutoff.
Generate twice from the same recipe and compare both packed bytes and
manifest. Decode and replay the packed boards. A partial pack is a failure.
Check the resulting difficulty curve by hand before committing to volume.
