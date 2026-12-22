# Coreward difficulty and larger fields

Proposed Rust design for [the offline pipeline](puzzle-pipeline.md).
Keep one exact solver. Give the generator a target profile and let the solver
report whether the board meets it. A larger mine gives room for more plans.
A narrow corridor across four screens can still be trivial.

## What the designer controls

These are starting hypotheses for playtesting. Each slot specifies one size
and one profile independently. Ranges are inclusive.

| Profile | Suggested field | Spare energy | Paid cuts | Minimum critical choices | Regional effect required |
| --- | --- | ---: | ---: | ---: | --- |
| Learn | 9×8 | 2 | 2–6 | 0 | No |
| Practice | 9×8 | 1 | 4–9 | 1 | Yes |
| Challenge | 12×10 | 0 | 6–12 | 2 | Yes |
| Deep | 18×16 | 0 | 9–18 | 3 | Yes |

A slot can override width, height, spare energy, minimum and maximum cuts,
minimum critical choices, maximum consecutive forced cuts, and whether the
regional effect must matter. Default the forced cut cap to unlimited until
we measure the reference levels. Record resolved values with the versioned
recipe. Reject invalid ranges. Use integer counts throughout.

Separately control how the generator builds the mine with material weights,
number of crystal formations, spacing between formations and bedrock layout.
For larger fields, place chambers around the important decisions and limit
connections between them. Avoid filling the extra area with mandatory dirt
cuts. Search effort and failed attempts are diagnostics only.

## Measuring a decision

1. Prove minimum energy M. Assign B = M + spare energy. For authored boards
   use their budget for analysis and flag any shortfall.
2. From a reachable state with R energy, group legal affordable cuts by
   resulting state and price. Walking around to deliver the same cut from a
   different tile counts once if the outcome matches. Preserve distinct beam
   outcomes. A cut wins eventually if its successor can finish for at most
   R minus its price.
3. Count a **critical choice** when exactly one outcome can still win and
   at least one losing alternative costs the same or less immediately.
   Count a **forced cut** when only one outcome is affordable. Record
   multiple viable alternatives as flexibility. A lone viable cut among
   visibly more expensive alternatives need not count as critical.
4. Stop counting when all crystals are gone and the exit is reachable.
   Report the canonical replay's counts and the minimum critical choices
   across **all** budget-winning routes. Apply the critical threshold to
   that minimum so a cheap bypass cannot pass as a hard puzzle. Apply the
   cut range to the shortest and longest winning routes in paid cuts.
   Measure the longest forced run over winning routes.
5. When required, disable the featured effect globally, leaving those
   crystals as ordinary one-energy objectives. Reject if a route still wins
   within B. A capped proof is inconclusive. Require a visible example of
   the effect in the replay even on teaching boards.

For example, with five energy left, two dirt cuts both cost one. The left
approach lets an emerald clear a basalt wall and finish for four more.
The right approach needs five more. This is a critical choice. Add one
energy and both approaches work. The geometry and optimal cost stay fixed.
The manifest should name the two cuts and show the remaining costs or proven
lower bounds so a designer can see what changed.

## Exact analysis within a budget

After the minimum search, use a memoized traversal keyed by the solver
state **and remaining energy**. Every paid cut clears at least one new
cell and reduces energy, so the graph is acyclic. Evaluate all affordable
outcomes, including branches that fail. A terminal win contributes zero
additional cuts and choices. A nonterminal state with no winning child
loses. For other states add the local choice indicator to the minimum
child choice count among winners. Likewise propagate minimum and maximum
cuts plus the longest forced prefix and run. Store a witness for the easiest
bypass. A feasible witness proves viability. Proving a loss requires ruling
out every continuation or a sound lower bound exceeding the budget.

Keep the original 60,000 insertion cap for optimal search as a first
benchmark. Give analysis a separate 60,000 distinct state-budget pairs and
the disabled-effect check its own 60,000 insertion cap per candidate.
Start with 64 attempts per slot. Limits belong to the recipe. Return
unknown for any incomplete required proof and skip the candidate. Report
which pass hit its limit. Never classify an unexplored option as losing.
Benchmark the larger fields before promising a campaign size. If needed,
first test an optimistic connectivity check that treats every non-bedrock
tile as open and accounts for remote reactions. Never reject a crystal
solely because the rig cannot walk to it.

## One mine across several screens

Keep a 9×8 viewport with 12-pixel tiles. Follow the rig, clamping at map
edges. An 18×16 field covers four viewport areas. It is one continuous
puzzle with one budget, one exit and persistent tunnels. Allow free camera
inspection before any cut and a return to the rig without spending energy.
Provide a small overview showing the rig, exit, crystals and viewport.
Let the player pan while previewing a reaction. Mark effects extending
past the edge. Require confirmation for the cut after inspection.

The camera is absent from search and replay. Flood fills, sapphire chains,
blasts and rays use world coordinates. Test a chain crossing both viewport
axes, a blast centered at a seam, and a beam ending at offscreen bedrock.
Record the bounding box of decisive reactions for visual review. A player
should be able to inspect a consequence before committing.

## Calibration

Start the nine-board review with Learn, Practice and Challenge in each
region. Also compare two optional experiments outside the pack. Try a
9×8 Challenge and an 18×16 Practice to isolate planning from navigation.
For each board compare retries, the first wrong cut, and time spent panning.
Ask players to explain the decisive reaction. If they missed a hidden
crystal, improve inspection before raising the difficulty rating.
