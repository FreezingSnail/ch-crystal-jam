//! Directed cut lower bound for boards with several reaction types.
use crate::{Board, Dir, Mask, Tile};
use std::{cmp::Reverse, collections::BinaryHeap};

/// Result of the directed-cut relaxation. `Unsupported` is returned for
/// boards whose reactions are not modelled by this relaxation (the eight-way
/// pulse gems); callers must fall back to another admissible bound or no bound
/// and must never treat `Unsupported` as an impossibility proof.
pub(crate) enum ConnectionBound {
    Unsupported,
    Impossible,
    Energy(u16),
}

/// Relax the rules to a directed network. Reaching a crystal grants *all*
/// its possible effects for free, even incompatible beam directions and
/// diagonal cavities. A real solution reaches every terminal in this graph
/// using a subset of its paid entries. Cleared crystals never fire again.
pub(crate) fn bound(
    b: &Board,
    cleared: Mask,
    root: u16,
    gems: &[u16],
    disabled: Option<Tile>,
) -> ConnectionBound {
    // New special gems add directional fan/split outcomes that this directed
    // relaxation does not model yet. Keep the bound unavailable on such boards
    // until the dedicated search-soundness task validates them.
    if b.tiles
        .iter()
        .any(|tile| matches!(tile, Tile::Topaz | Tile::Quartz | Tile::Aquamarine))
    {
        return ConnectionBound::Unsupported;
    }
    let n = b.tiles.len();
    let mut incoming = vec![Vec::new(); n];
    let cost: Vec<u16> = b
        .tiles
        .iter()
        .enumerate()
        .map(|(i, t)| {
            if cleared.get(i as u16) {
                0
            } else {
                t.cost().unwrap_or(0)
            }
        })
        .collect();
    for &g in gems {
        let t = b.tiles[g as usize];
        if Some(t) == disabled {
            continue;
        }
        match t {
            Tile::Sapphire => {
                for d in Dir::ALL {
                    if let Some(next) = b.neighbors(g, d) {
                        // An edge-connected sapphire group clears together and
                        // relays the incoming direction to any adjacent gem.
                        if b.tile(next).is_some_and(Tile::is_crystal) {
                            incoming[next as usize].push(g)
                        }
                    }
                }
            }
            Tile::Ruby => {
                for y in (g / b.width).saturating_sub(1)..=(g / b.width + 1).min(b.height - 1) {
                    for x in (g % b.width).saturating_sub(1)..=(g % b.width + 1).min(b.width - 1) {
                        incoming[(y * b.width + x) as usize].push(g);
                    }
                }
            }
            Tile::Emerald => {
                for d in Dir::ALL {
                    let mut pos = g;
                    while let Some(next) = b.neighbors(pos, d) {
                        if b.tile(next) == Some(Tile::Bedrock) {
                            break;
                        }
                        incoming[next as usize].push(g);
                        pos = next;
                    }
                }
            }
            Tile::Amethyst => {
                // The turn can leave an amethyst in any direction, so grant
                // all four rays for an admissible lower bound.
                for d in Dir::ALL {
                    let mut pos = g;
                    while let Some(next) = b.neighbors(pos, d) {
                        if b.tile(next) == Some(Tile::Bedrock) {
                            break;
                        }
                        incoming[next as usize].push(g);
                        pos = next;
                    }
                }
            }
            Tile::Start
            | Tile::Exit
            | Tile::Dirt
            | Tile::Stone
            | Tile::Basalt
            | Tile::Bedrock
            | Tile::Tunnel
            | Tile::Topaz
            | Tile::Quartz
            | Tile::Aquamarine => unreachable!(),
        }
    }

    // Reverse distances to a terminal give a potential. Truncate at the
    // root distance D. The drop across a paid entry into v is at most
    // min(cost[v], D-dist[v]); free arcs cannot drop. Every solution path
    // to this terminal therefore consumes at least D of those charges.
    // Remove the charges before the next terminal so shared cuts never
    // get billed twice. Restricting the set of terminals is always safe.
    let estimate = |goals: &[u16], mut cost: Vec<u16>| -> Option<u16> {
        let mut total = 0;
        let mut dist = vec![u16::MAX; n];
        let mut queue = BinaryHeap::new();
        for &goal in goals {
            queue.clear();
            dist.fill(u16::MAX);
            dist[goal as usize] = 0;
            queue.push(Reverse((0, goal)));
            let price = loop {
                let Reverse((d, v)) = queue.pop()?;
                let i = v as usize;
                if d != dist[i] {
                    continue;
                }
                if v == root {
                    break d;
                }
                let mut relax = |p: u16, next: u16| {
                    if next < dist[p as usize] {
                        dist[p as usize] = next;
                        queue.push(Reverse((next, p)));
                    }
                };
                for &p in &incoming[i] {
                    relax(p, d)
                }
                for dir in Dir::ALL {
                    if let Some(p) = b.neighbors(v, dir) {
                        if b.tile(p) != Some(Tile::Bedrock) {
                            relax(p, d + cost[i])
                        }
                    }
                }
            };
            total += price;
            for (c, &d) in cost.iter_mut().zip(&dist) {
                *c = c.saturating_sub(price.saturating_sub(d))
            }
        }
        Some(total)
    };
    let mut goals: Vec<_> = gems.iter().copied().take(20).chain([b.exit]).collect();
    let Some(forward) = estimate(&goals, cost.clone()) else {
        return ConnectionBound::Impossible;
    };
    goals.reverse();
    let Some(backward) = estimate(&goals, cost) else {
        return ConnectionBound::Impossible;
    };
    ConnectionBound::Energy(forward.max(backward))
}
