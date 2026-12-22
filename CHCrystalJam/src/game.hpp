#pragma once
// Pure excavation rules: no Arduino, CHGame, heap or recursion. Host-tested.

#include <cstdint>

#include "levels.hpp"

namespace game {

constexpr uint16_t MAX_CELLS = levels::MAX_CELLS;
constexpr uint16_t INVALID_CELL = 0xFFFF;
constexpr uint8_t MAX_CUTS = 254;

enum Dir : uint8_t { UP = 0, RIGHT = 1, DOWN = 2, LEFT = 3, NE, SE, SW, NW };
enum Msg : uint8_t {
  MSG_NONE = 0,
  MSG_BEDROCK = 1,
  MSG_NEED_ENERGY = 2,
  MSG_COLLECT_ALL = 3,
  MSG_NO_CUTS = 4
};

struct Target {
  uint16_t cell;
  uint8_t tile;
  uint8_t cost;
};

struct State {
  uint8_t board[MAX_CELLS];
  uint16_t queue[MAX_CELLS];              // packed (cell << 3) | dir code
  uint8_t queued[(MAX_CELLS + 7) / 8];     // 113 bytes
  uint8_t groupSeen[(MAX_CELLS + 7) / 8];  // 113 bytes
  uint16_t groupQueue[MAX_CELLS];          // exact BFS order scratch
  uint16_t cuts[MAX_CUTS];                 // 508 bytes
  const uint8_t* pack;
  uint16_t packSize;
  uint16_t levelCount;
  uint16_t cells;
  uint16_t pos;
  uint8_t slot;
  uint8_t width, height;
  uint8_t energy;     // remaining
  uint8_t energyMax;  // decoded limit
  uint8_t aim;        // Dir code
  uint8_t cutCount;
  uint16_t gemsLeft;
  uint16_t previewCount;
  uint16_t queuedTail;  // queue entries whose bits are set in queued mask
  uint8_t msg;
  uint8_t msgArg;
  bool won;
};

inline bool isGem(uint8_t tile) {
  return tile == levels::SAPPHIRE || tile == levels::RUBY ||
         tile == levels::EMERALD || tile == levels::AMETHYST ||
         (tile >= levels::TOPAZ && tile <= levels::AQUAMARINE);
}

inline uint8_t tileCost(uint8_t tile) {
  switch (tile) {
    case levels::TUNNEL:
    case levels::EXIT:
      return 0;
    case levels::DIRT:
      return 1;
    case levels::STONE:
    case levels::TOPAZ:
    case levels::QUARTZ:
    case levels::AQUAMARINE:
      return 2;
    case levels::BASALT:
      return 3;
    case levels::SAPPHIRE:
    case levels::RUBY:
    case levels::EMERALD:
    case levels::AMETHYST:
      return 1;
    default:
      return 0xFF;  // bedrock, start or unknown: impassable
  }
}

inline uint16_t packedCut(uint16_t origin, Dir dir) {
  return static_cast<uint16_t>((static_cast<uint16_t>(origin) << 2) |
                               static_cast<uint8_t>(dir));
}

namespace detail {

inline bool bitSet(const uint8_t* mask, uint16_t index) {
  return ((mask[index >> 3] >> (index & 7u)) & 1u) != 0;
}

inline void setBit(uint8_t* mask, uint16_t index) {
  mask[index >> 3] = static_cast<uint8_t>(
      mask[index >> 3] | static_cast<uint8_t>(1u << (index & 7u)));
}

inline void clearMask(uint8_t* mask) {
  for (uint16_t i = 0; i < (MAX_CELLS + 7) / 8; ++i) mask[i] = 0;
}

inline void walkTo(State& s, uint16_t cell) {
  s.pos = cell;
  if (s.board[cell] == levels::EXIT) {
    if (s.gemsLeft == 0) {
      s.won = true;
    } else {
      s.msg = MSG_COLLECT_ALL;
      s.msgArg = 0;
    }
  }
}

inline void footprintAdd(State& s, uint16_t& tail, uint16_t cell, Dir dir) {
  if (cell >= MAX_CELLS || bitSet(s.queued, cell)) return;
  setBit(s.queued, cell);
  s.queue[tail] = static_cast<uint16_t>(
      (static_cast<uint16_t>(cell << 3)) | static_cast<uint8_t>(dir));
  tail++;
}

// Clear only the bits set by the previous footprint when it was small; fall
// back to clearing the whole 113-byte mask for large footprints.
inline void clearQueuedMask(State& s) {
  if (s.queuedTail > 0 && s.queuedTail <= 64) {
    for (uint16_t i = 0; i < s.queuedTail; ++i) {
      const uint16_t cell = static_cast<uint16_t>(s.queue[i] >> 3);
      s.queued[cell >> 3] = static_cast<uint8_t>(
          s.queued[cell >> 3] & static_cast<uint8_t>(~(1u << (cell & 7u))));
    }
  } else {
    clearMask(s.queued);
  }
  s.queuedTail = 0;
}

}  // namespace detail

inline bool load(State& s, const uint8_t* pack, uint16_t packSize,
                 uint16_t levelCount, uint8_t slot) {
  levels::Info info;
  if (!levels::decode(pack, packSize, levelCount,
                      static_cast<uint16_t>(slot), s.board, MAX_CELLS,
                      info)) {
    return false;
  }
  s.pack = pack;
  s.packSize = packSize;
  s.levelCount = levelCount;
  s.slot = slot;
  s.cells = info.cells;
  s.width = info.width;
  s.height = info.height;
  s.pos = info.start;
  s.energy = info.energy;
  s.energyMax = info.energy;
  s.aim = RIGHT;
  s.cutCount = 0;
  s.won = false;
  s.msg = MSG_NONE;
  s.msgArg = 0;
  s.previewCount = 0;
  detail::clearMask(s.queued);
  s.queuedTail = 0;
  uint16_t gems = 0;
  for (uint16_t i = 0; i < info.cells; ++i) {
    if (isGem(s.board[i])) gems++;
  }
  s.gemsLeft = gems;
  return true;
}

inline bool loadBuiltin(State& s, uint16_t slot) {
  if (slot > 0xFFu) return false;
  return load(s, levels::packData(), levels::packSize(), levels::slotCount(),
              static_cast<uint8_t>(slot));
}

inline bool restart(State& s) {
  if (s.pack == nullptr) return false;
  const uint8_t* pack = s.pack;
  const uint16_t packSize = s.packSize;
  const uint16_t levelCount = s.levelCount;
  const uint8_t slot = s.slot;
  return load(s, pack, packSize, levelCount, slot);
}

inline uint16_t nextCell(uint16_t cell, Dir dir, uint8_t width,
                         uint8_t height) {
  if (width == 0 || height == 0) return INVALID_CELL;
  const int32_t w = width;
  const int32_t total = w * static_cast<int32_t>(height);
  const int32_t i = static_cast<int32_t>(cell);
  if (i >= total) return INVALID_CELL;
  const int32_t col = i % w;
  switch (dir) {
    case UP: return i >= w ? i-w : INVALID_CELL;
    case DOWN: return i+w < total ? i+w : INVALID_CELL;
    case RIGHT: return col+1 < w ? i+1 : INVALID_CELL;
    case LEFT: return col ? i-1 : INVALID_CELL;
    case NE: return i >= w && col+1 < w ? i-w+1 : INVALID_CELL;
    case SE: return i+w < total && col+1 < w ? i+w+1 : INVALID_CELL;
    case SW: return i+w < total && col ? i+w-1 : INVALID_CELL;
    case NW: return i >= w && col ? i-w-1 : INVALID_CELL;
    default: return INVALID_CELL;
  }
}

inline Target target(const State& s) {
  Target t;
  const uint16_t i = nextCell(s.pos, static_cast<Dir>(s.aim), s.width,
                              s.height);
  if (i == INVALID_CELL) {
    t.cell = INVALID_CELL;
    t.tile = 0xFF;
    t.cost = 0xFF;
    return t;
  }
  t.cell = i;
  t.tile = s.board[i];
  t.cost = tileCost(t.tile);
  return t;
}

inline uint16_t computeFootprint(State& s, uint16_t cell, Dir dir) {
  detail::clearQueuedMask(s);
  if (cell >= s.cells || cell >= MAX_CELLS) return 0;
  uint16_t tail = 0;
  detail::footprintAdd(s, tail, cell, dir);
  uint16_t head = 0;
  const uint8_t width = s.width;
  const uint8_t height = s.height;
  const Dir groupDirs[4] = {UP, DOWN, LEFT, RIGHT};
  const Dir sideDirs[4] = {UP, RIGHT, DOWN, LEFT};
  while (head < tail) {
    const uint16_t entry = s.queue[head++];
    const uint16_t j = static_cast<uint16_t>(entry >> 3);
    const Dir d = static_cast<Dir>(entry & 7u);
    const uint8_t v = s.board[j];
    if (v == levels::TUNNEL || v == levels::BEDROCK || v == levels::EXIT) {
      continue;
    }
    if (v == levels::SAPPHIRE) {
      detail::clearMask(s.groupSeen);
      uint16_t gtail = 0;
      detail::setBit(s.groupSeen, j);
      s.groupQueue[gtail++] = j;
      uint16_t ghead = 0;
      while (ghead < gtail) {
        const uint16_t k = s.groupQueue[ghead++];
        for (uint8_t n = 0; n < 4; ++n) {
          const uint16_t neighbor =
              nextCell(k, groupDirs[n], width, height);
          if (neighbor != INVALID_CELL && s.board[neighbor] == v &&
              !detail::bitSet(s.groupSeen, neighbor)) {
            detail::setBit(s.groupSeen, neighbor);
            s.groupQueue[gtail++] = neighbor;
          }
        }
      }
      for (uint16_t g = 0; g < gtail; ++g) {
        detail::footprintAdd(s, tail, s.groupQueue[g], d);
      }
      for (uint8_t n = 0; n < 4; ++n) {
        const uint16_t k = nextCell(j, sideDirs[n], width, height);
        if (k != INVALID_CELL && isGem(s.board[k])) {
          detail::footprintAdd(s, tail, k, d);
        }
      }
    } else if (v == levels::RUBY) {
      const int x = j % width, y = j / width;
      for (int row = y-1; row <= y+1; ++row)
        for (int col = x-1; col <= x+1; ++col)
          if (row >= 0 && row < height && col >= 0 && col < width)
            detail::footprintAdd(s, tail, row * width + col, d);
    } else if (isGem(v)) {
      // FIFO order determines the incoming direction of a shared target.
      constexpr Dir compass[] = {UP, NE, RIGHT, SE, DOWN, SW, LEFT, NW};
      const int heading = (d & 3) * 2 + (d >= NE);
      auto fire = [&](int angle) {
        const Dir ray = compass[angle & 7];
        uint16_t k = nextCell(j, ray, width, height);
        while (k != INVALID_CELL && s.board[k] != levels::BEDROCK) {
          detail::footprintAdd(s, tail, k, ray);
          if (s.board[k] == levels::AMETHYST || s.board[k] == levels::AQUAMARINE) break;
          k = nextCell(k, ray, width, height);
        }
      };
      switch (v) {
        case levels::EMERALD: fire(heading); break;
        case levels::AMETHYST: fire(heading+2); break;
        case levels::TOPAZ: fire(heading); fire(heading-1); fire(heading+1); break;
        case levels::QUARTZ: for (int a=1; a<8; a+=2) fire(a); break;
        case levels::AQUAMARINE: fire(heading-2); fire(heading+2); break;
      }
    }
  }
  s.queuedTail = tail;
  return tail;
}

inline void refreshPreview(State& s) {
  if (s.won) {
    s.previewCount = 0;
    return;
  }
  const Target t = target(s);
  if (t.cell == INVALID_CELL || t.tile == levels::BEDROCK ||
      t.cost == 0 || t.cost == 0xFF) {
    s.previewCount = 0;
    return;
  }
  s.previewCount = computeFootprint(s, t.cell, static_cast<Dir>(s.aim));
}

inline void pressDir(State& s, Dir dir) {
  s.msg = MSG_NONE;
  s.msgArg = 0;
  if (s.won || dir > LEFT) return;
  s.aim = static_cast<uint8_t>(dir);
  const uint16_t i = nextCell(s.pos, dir, s.width, s.height);
  if (i == INVALID_CELL) return;
  const uint8_t tile = s.board[i];
  if (tile == levels::TUNNEL || tile == levels::EXIT) {
    detail::walkTo(s, i);
  }
}

inline void pressA(State& s) {
  s.msg = MSG_NONE;
  s.msgArg = 0;
  if (s.won) return;
  const Target t = target(s);
  if (t.cell == INVALID_CELL || t.tile == levels::BEDROCK ||
      t.cost == 0xFF) {
    s.msg = MSG_BEDROCK;
    return;
  }
  if (t.cost == 0) {
    detail::walkTo(s, t.cell);
    return;
  }
  if (s.energy < t.cost) {
    s.msg = MSG_NEED_ENERGY;
    s.msgArg = t.cost;
    return;
  }
  if (s.cutCount < MAX_CUTS) {
    s.cuts[s.cutCount] = packedCut(s.pos, static_cast<Dir>(s.aim));
    s.cutCount++;
  }
  s.energy = static_cast<uint8_t>(s.energy - t.cost);
  const uint16_t queuedCount =
      computeFootprint(s, t.cell, static_cast<Dir>(s.aim));
  for (uint16_t idx = 0; idx < queuedCount; ++idx) {
    const uint16_t cell = static_cast<uint16_t>(s.queue[idx] >> 3);
    const uint8_t tile = s.board[cell];
    if (tile == levels::TUNNEL || tile == levels::EXIT ||
        tile == levels::BEDROCK) {
      continue;
    }
    if (isGem(tile) && s.gemsLeft > 0) s.gemsLeft--;
    s.board[cell] = levels::TUNNEL;
  }
  s.pos = t.cell;
}

// Undo by replay: pop the last paid cut, reload the source puzzle, silently
// reapply remaining cuts, then restore the rig to the popped cut's origin/aim.
inline bool undo(State& s) {
  if (s.won) return false;
  if (s.cutCount == 0) {
    s.msg = MSG_NO_CUTS;
    s.msgArg = 0;
    return false;
  }
  const uint16_t popped = s.cuts[s.cutCount - 1];
  s.cutCount--;
  levels::Info info;
  if (!levels::decode(s.pack, s.packSize, s.levelCount,
                      static_cast<uint16_t>(s.slot), s.board, MAX_CELLS,
                      info)) {
    return false;
  }
  s.cells = info.cells;
  s.width = info.width;
  s.height = info.height;
  s.pos = info.start;
  s.aim = RIGHT;
  s.energy = info.energy;
  s.energyMax = info.energy;
  uint16_t gems = 0;
  for (uint16_t i = 0; i < info.cells; ++i) {
    if (isGem(s.board[i])) gems++;
  }
  s.gemsLeft = gems;
  s.won = false;
  s.msg = MSG_NONE;
  s.msgArg = 0;
  s.previewCount = 0;

  for (uint8_t i = 0; i < s.cutCount; ++i) {
    const uint16_t entry = s.cuts[i];
    const uint16_t origin = static_cast<uint16_t>(entry >> 2);
    const Dir dir = static_cast<Dir>(entry & 3u);
    s.pos = origin;
    s.aim = static_cast<uint8_t>(dir);
    const uint16_t targetCell = nextCell(origin, dir, s.width, s.height);
    if (targetCell == INVALID_CELL || targetCell >= s.cells) return false;
    const uint8_t cost = tileCost(s.board[targetCell]);
    if (cost == 0xFF || s.energy < cost) return false;
    s.energy = static_cast<uint8_t>(s.energy - cost);
    const uint16_t queuedCount = computeFootprint(s, targetCell, dir);
    for (uint16_t idx = 0; idx < queuedCount; ++idx) {
      const uint16_t cell = static_cast<uint16_t>(s.queue[idx] >> 3);
      const uint8_t tile = s.board[cell];
      if (tile == levels::TUNNEL || tile == levels::EXIT ||
          tile == levels::BEDROCK) {
        continue;
      }
      if (isGem(tile) && s.gemsLeft > 0) s.gemsLeft--;
      s.board[cell] = levels::TUNNEL;
    }
    s.pos = targetCell;
  }

  s.pos = static_cast<uint16_t>(popped >> 2);
  s.aim = static_cast<uint8_t>(popped & 3u);
  s.msg = MSG_NONE;
  s.msgArg = 0;
  s.won = false;
  return true;
}

}  // namespace game
