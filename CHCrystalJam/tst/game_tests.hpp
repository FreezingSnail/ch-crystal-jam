#pragma once
// Framework-free host tests for game.hpp. Returns the failure count.

#include <cstdint>
#include <fstream>
#include <iostream>
#include <sstream>
#include <string>
#include <vector>

#include "game.hpp"

namespace game_tests {
namespace detail {

inline int checks = 0;
inline int failures = 0;
inline int fixtureLevels = 0;
inline int fixtureSynth = 0;
inline int routeSteps = 0;
inline int undoSteps = 0;
inline int synthSteps = 0;

inline void expect(bool condition, const std::string& message) {
  checks++;
  if (!condition) {
    failures++;
    std::cout << "FAIL " << message << "\n";
  }
}

inline void writeU16(std::vector<uint8_t>& bytes, size_t index,
                     uint16_t value) {
  bytes[index] = static_cast<uint8_t>(value & 0xff);
  bytes[index + 1] = static_cast<uint8_t>((value >> 8) & 0xff);
}

struct BitWriter {
  std::vector<uint8_t> bytes;
  uint8_t current = 0;
  int used = 0;

  void write(uint32_t value, int bits) {
    for (int i = bits - 1; i >= 0; --i) {
      current = static_cast<uint8_t>(
          (current << 1) | ((value >> i) & 1u));
      used++;
      if (used == 8) {
        bytes.push_back(current);
        current = 0;
        used = 0;
      }
    }
  }

  void finish() {
    if (used != 0) {
      bytes.push_back(
          static_cast<uint8_t>((current << (8 - used)) & 0xff));
      current = 0;
      used = 0;
    }
  }
};

inline int idForSymbol(char symbol) {
  switch (symbol) {
    case '@':
      return 0;
    case '>':
      return 1;
    case 'd':
      return 2;
    case '#':
      return 3;
    case 's':
      return 4;
    case 'r':
      return 5;
    case 'g':
      return 6;
    case 'a':
      return 7;
    case '.':
      return 8;
    default:
      return -1;
  }
}

inline uint8_t tileForSymbol(char symbol) {
  switch (symbol) {
    case '@':
    case '.':
      return levels::TUNNEL;
    case '>':
      return levels::EXIT;
    case 'd':
      return levels::DIRT;
    case '#':
      return levels::BEDROCK;
    case 's':
      return levels::SAPPHIRE;
    case 'r':
      return levels::RUBY;
    case 'g':
      return levels::EMERALD;
    case 'a':
      return levels::AMETHYST;
    case '+':
      return levels::BASALT;
    case 'o':
      return levels::STONE;
    default:
      return 0xFF;
  }
}

inline bool writeSymbol(BitWriter& writer, char symbol) {
  if (symbol == '+') {
    writer.write(0, 1);
    return true;
  }
  if (symbol == 'o') {
    writer.write(2, 2);
    return true;
  }
  const int id = idForSymbol(symbol);
  if (id < 0) return false;
  writer.write(3, 2);
  writer.write(static_cast<uint32_t>(id), 5);
  return true;
}

inline std::vector<uint8_t> makeSinglePack(const std::string& cells,
                                           int width, int height,
                                           int energy,
                                           const std::string& label) {
  std::vector<uint8_t> record;
  record.push_back(static_cast<uint8_t>(width));
  record.push_back(static_cast<uint8_t>(height));
  record.push_back(static_cast<uint8_t>(energy));
  BitWriter writer;
  bool symbolsOk = true;
  for (char symbol : cells) {
    if (!writeSymbol(writer, symbol)) {
      symbolsOk = false;
      expect(false, label + " unsupported symbol " +
                            std::string(1, symbol));
      break;
    }
  }
  expect(symbolsOk, label + " symbols encode");
  writer.finish();
  record.insert(record.end(), writer.bytes.begin(), writer.bytes.end());
  std::vector<uint8_t> pack(4 + record.size(), 0);
  writeU16(pack, 0, 0);
  writeU16(pack, 2, static_cast<uint16_t>(record.size()));
  for (size_t i = 0; i < record.size(); ++i) {
    pack[4 + i] = record[i];
  }
  return pack;
}

inline std::string locateFixture() {
  const std::string sourcePath = __FILE__;
  const size_t slash = sourcePath.find_last_of("/\\");
  if (slash != std::string::npos) {
    const std::string beside =
        sourcePath.substr(0, slash + 1) + "coreward_traces.txt";
    std::ifstream probe(beside.c_str());
    if (probe.good()) return beside;
  }
  const char* fallbacks[] = {
      "tst/coreward_traces.txt",
      "CHCrystalJam/tst/coreward_traces.txt",
      "coreward_traces.txt",
  };
  for (const char* fallback : fallbacks) {
    std::ifstream probe(fallback);
    if (probe.good()) return fallback;
  }
  return "";
}

struct ExpectedState {
  int pos = 0;
  int aim = 0;
  int energy = 0;
  int won = 0;
  int msg = 0;
  int msgArg = 0;
  int cuts = 0;
  std::string board;
};

inline bool parseExpected(std::istringstream& fields, ExpectedState& out) {
  return static_cast<bool>(fields >> out.pos >> out.aim >> out.energy >>
                           out.won >> out.msg >> out.msgArg >> out.cuts >>
                           out.board);
}

inline bool boardsEqual(const game::State& a, const game::State& b) {
  if (a.cells != b.cells) return false;
  for (uint16_t i = 0; i < a.cells; ++i) {
    if (a.board[i] != b.board[i]) return false;
  }
  return true;
}

inline void compareState(const game::State& s, const ExpectedState& e,
                         int width, int height, int maxEnergy,
                         const std::string& label) {
  expect(s.width == width && s.height == height,
         label + " dimensions");
  expect(s.cells == static_cast<uint16_t>(width) * height,
         label + " cells");
  expect(s.energyMax == maxEnergy, label + " energyMax");
  expect(s.pos == e.pos,
         label + " pos " + std::to_string(s.pos) + " vs " +
             std::to_string(e.pos));
  expect(s.aim == e.aim,
         label + " aim " + std::to_string(s.aim) + " vs " +
             std::to_string(e.aim));
  expect(s.energy == e.energy,
         label + " energy " + std::to_string(s.energy) + " vs " +
             std::to_string(e.energy));
  expect(s.won == (e.won != 0),
         label + " won " + std::to_string(s.won ? 1 : 0) + " vs " +
             std::to_string(e.won));
  expect(s.msg == e.msg,
         label + " msg " + std::to_string(s.msg) + " vs " +
             std::to_string(e.msg));
  expect(s.msgArg == e.msgArg,
         label + " msgArg " + std::to_string(s.msgArg) + " vs " +
             std::to_string(e.msgArg));
  expect(s.cutCount == e.cuts,
         label + " cuts " + std::to_string(s.cutCount) + " vs " +
             std::to_string(e.cuts));
  expect(e.board.size() == s.cells, label + " board length");
  if (e.board.size() != s.cells) return;
  int mismatch = -1;
  for (uint16_t i = 0; i < s.cells; ++i) {
    const uint8_t expected = tileForSymbol(e.board[i]);
    if (expected == 0xFF || s.board[i] != expected) {
      mismatch = static_cast<int>(i);
      break;
    }
  }
  if (mismatch < 0) {
    expect(true, label + " board");
  } else {
    expect(false, label + " board mismatch at " +
                       std::to_string(mismatch) + " expected " +
                       std::string(1, e.board[static_cast<size_t>(mismatch)]) +
                       " got tile " +
                       std::to_string(s.board[static_cast<size_t>(mismatch)]));
  }
}

inline void applyFootprintDirect(game::State& s, uint16_t cell) {
  const uint16_t count =
      game::computeFootprint(s, cell, static_cast<game::Dir>(s.aim));
  for (uint16_t idx = 0; idx < count; ++idx) {
    const uint16_t target = static_cast<uint16_t>(s.queue[idx] >> 3);
    const uint8_t tile = s.board[target];
    if (tile == levels::TUNNEL || tile == levels::EXIT ||
        tile == levels::BEDROCK) {
      continue;
    }
    if (game::isGem(tile) && s.gemsLeft > 0) s.gemsLeft--;
    s.board[target] = levels::TUNNEL;
  }
  s.pos = cell;
}

inline void checkPreviewConsistency(game::State& s,
                                    const std::string& label) {
  game::refreshPreview(s);
  const uint16_t previewLen = s.previewCount;
  uint16_t saved[game::MAX_CELLS];
  const uint16_t copyLen =
      previewLen <= game::MAX_CELLS ? previewLen : static_cast<uint16_t>(0);
  for (uint16_t i = 0; i < copyLen; ++i) saved[i] = s.queue[i];
  const game::Target t = game::target(s);
  uint16_t expected = 0;
  if (!s.won && t.cell != game::INVALID_CELL &&
      t.tile != levels::BEDROCK && t.cost != 0 && t.cost != 0xFF) {
    expected = game::computeFootprint(s, t.cell,
                                      static_cast<game::Dir>(s.aim));
  }
  expect(previewLen == expected,
         label + " previewCount " + std::to_string(previewLen) + " vs " +
             std::to_string(expected));
  if (previewLen == expected) {
    if (expected > 0) {
      bool sameQueue = copyLen == previewLen;
      for (uint16_t i = 0; i < expected && sameQueue; ++i) {
        if (saved[i] != s.queue[i]) sameQueue = false;
      }
      expect(sameQueue, label + " preview queue matches computeFootprint");
    } else {
      expect(true, label + " empty preview");
    }
  } else {
    expect(false, label + " preview queue skip");
  }
}

inline bool applyAction(game::State& s, char action,
                        const std::string& label) {
  switch (action) {
    case 'U':
      game::pressDir(s, game::UP);
      return true;
    case 'R':
      game::pressDir(s, game::RIGHT);
      return true;
    case 'D':
      game::pressDir(s, game::DOWN);
      return true;
    case 'L':
      game::pressDir(s, game::LEFT);
      return true;
    case 'A': {
      game::State copy = s;
      const game::Target t = game::target(copy);
      const bool paid = !copy.won && t.cell != game::INVALID_CELL &&
                        t.tile != levels::BEDROCK && t.cost != 0 &&
                        t.cost != 0xFF && copy.energy >= t.cost;
      if (paid) {
        copy.energy = static_cast<uint8_t>(copy.energy - t.cost);
        applyFootprintDirect(copy, t.cell);
      }
      game::pressA(s);
      if (paid) {
        expect(boardsEqual(copy, s) && copy.pos == s.pos &&
                   copy.energy == s.energy &&
                   copy.gemsLeft == s.gemsLeft,
               label + " commit matches computeFootprint");
      }
      return true;
    }
    case 'B': {
      const uint8_t beforeCuts = s.cutCount;
      const bool ok = game::undo(s);
      if (beforeCuts > 0) {
        expect(ok, label + " undo returned true");
        expect(s.cutCount == static_cast<uint8_t>(beforeCuts - 1),
               label + " undo cuts decrement one");
        expect(s.msg == game::MSG_NONE && s.msgArg == 0,
               label + " undo cleared message");
        expect(!s.won, label + " undo cleared won");
        expect(s.previewCount == 0, label + " undo reset preview");
      } else {
        expect(!ok, label + " empty undo returned false");
        expect(s.msg == game::MSG_NO_CUTS && s.msgArg == 0,
               label + " empty undo message");
      }
      return true;
    }
    case 'S': {
      const bool ok = game::restart(s);
      expect(ok, label + " restart returned true");
      return true;
    }
    default:
      expect(false, label + " unknown action " + std::string(1, action));
      return false;
  }
}

inline void testConstantsAndLayout() {
  expect(game::MAX_CELLS == levels::MAX_CELLS, "MAX_CELLS matches levels");
  expect(game::MAX_CELLS == 900, "MAX_CELLS is 900");
  expect(game::INVALID_CELL == 0xFFFF, "INVALID_CELL is 0xFFFF");
  expect(game::MAX_CUTS == 254, "MAX_CUTS is 254");
  expect(game::UP == 0 && game::RIGHT == 1 && game::DOWN == 2 &&
             game::LEFT == 3,
         "Dir codes");
  expect(game::MSG_NONE == 0 && game::MSG_BEDROCK == 1 &&
             game::MSG_NEED_ENERGY == 2 && game::MSG_COLLECT_ALL == 3 &&
             game::MSG_NO_CUTS == 4,
         "Msg codes");
  game::State probe{};
  expect(sizeof(probe.board) == 900, "board bytes");
  expect(sizeof(probe.queue) == 1800, "queue bytes");
  expect(sizeof(probe.queued) == 113, "queued mask bytes");
  expect(sizeof(probe.groupSeen) == 113, "group mask bytes");
  expect(sizeof(probe.groupQueue) == 1800, "group queue bytes");
  expect(sizeof(probe.cuts) == 508, "cuts bytes");
}

inline void testMappingsAndPackedCut() {
  expect(game::isGem(levels::SAPPHIRE), "sapphire is gem");
  expect(game::isGem(levels::RUBY), "ruby is gem");
  expect(game::isGem(levels::EMERALD), "emerald is gem");
  expect(game::isGem(levels::AMETHYST), "amethyst is gem");
  expect(!game::isGem(levels::DIRT) && !game::isGem(levels::STONE) &&
             !game::isGem(levels::BASALT) && !game::isGem(levels::TUNNEL) &&
             !game::isGem(levels::EXIT) && !game::isGem(levels::BEDROCK),
         "non-gems");
  expect(game::tileCost(levels::TUNNEL) == 0, "tunnel cost 0");
  expect(game::tileCost(levels::EXIT) == 0, "exit cost 0");
  expect(game::tileCost(levels::DIRT) == 1, "dirt cost 1");
  expect(game::tileCost(levels::STONE) == 2, "stone cost 2");
  expect(game::tileCost(levels::BASALT) == 3, "basalt cost 3");
  expect(game::tileCost(levels::SAPPHIRE) == 1, "sapphire cost 1");
  expect(game::tileCost(levels::RUBY) == 1, "ruby cost 1");
  expect(game::tileCost(levels::EMERALD) == 1, "emerald cost 1");
  expect(game::tileCost(levels::AMETHYST) == 1, "amethyst cost 1");
  expect(game::tileCost(levels::BEDROCK) == 0xFF, "bedrock cost 0xFF");
  expect(game::tileCost(levels::START) == 0xFF, "start cost 0xFF");
  expect(game::packedCut(0, game::UP) == 0, "packedCut 0 up");
  expect(game::packedCut(0, game::RIGHT) == 1, "packedCut 0 right");
  expect(game::packedCut(256, game::DOWN) ==
             static_cast<uint16_t>((256u << 2) | 2u),
         "packedCut 256 down");
  expect(game::packedCut(899, game::LEFT) ==
             static_cast<uint16_t>((899u << 2) | 3u),
         "packedCut 899 left");
}

inline void testNextCell() {
  using game::nextCell;
  const uint16_t bad = game::INVALID_CELL;
  // 16x17: indices 255 and 256 are on a row boundary.
  expect(nextCell(255, game::RIGHT, 16, 17) == bad, "255 right wraps");
  expect(nextCell(256, game::LEFT, 16, 17) == bad, "256 left wraps");
  expect(nextCell(255, game::DOWN, 16, 17) == 271, "255 down 271");
  expect(nextCell(271, game::UP, 16, 17) == 255, "271 up 255");
  expect(nextCell(256, game::UP, 16, 17) == 240, "256 up 240");
  expect(nextCell(240, game::DOWN, 16, 17) == 256, "240 down 256");
  expect(nextCell(255, game::LEFT, 16, 17) == 254, "255 left 254");
  expect(nextCell(256, game::RIGHT, 16, 17) == 257, "256 right 257");
  expect(nextCell(271, game::RIGHT, 16, 17) == bad, "271 right edge");
  expect(nextCell(256, game::DOWN, 16, 17) == bad, "256 down edge");
  expect(nextCell(0, game::UP, 16, 17) == bad, "0 up edge");
  expect(nextCell(0, game::LEFT, 16, 17) == bad, "0 left edge");
  // 30x30: index 899 boundary.
  expect(nextCell(0, game::DOWN, 30, 30) == 30, "0 down 30");
  expect(nextCell(0, game::RIGHT, 30, 30) == 1, "0 right 1");
  expect(nextCell(29, game::RIGHT, 30, 30) == bad, "29 right edge");
  expect(nextCell(30, game::LEFT, 30, 30) == bad, "30 left edge");
  expect(nextCell(30, game::UP, 30, 30) == 0, "30 up 0");
  expect(nextCell(899, game::DOWN, 30, 30) == bad, "899 down edge");
  expect(nextCell(899, game::RIGHT, 30, 30) == bad, "899 right edge");
  expect(nextCell(899, game::UP, 30, 30) == 869, "899 up 869");
  expect(nextCell(899, game::LEFT, 30, 30) == 898, "899 left 898");
  expect(nextCell(870, game::LEFT, 30, 30) == bad, "870 left edge");
  expect(nextCell(29, game::DOWN, 30, 30) == 59, "29 down 59");
  // Width 1 matches rules.js offset arithmetic.
  expect(nextCell(1, game::UP, 1, 3) == 0, "width1 1 up 0");
  expect(nextCell(1, game::DOWN, 1, 3) == 2, "width1 1 down 2");
  expect(nextCell(1, game::LEFT, 1, 3) == bad, "width1 left edge");
  expect(nextCell(1, game::RIGHT, 1, 3) == bad, "width1 right edge");
  expect(nextCell(2, game::DOWN, 1, 3) == bad, "width1 2 down edge");
  expect(nextCell(0, game::UP, 1, 3) == bad, "width1 0 up edge");
  expect(nextCell(0, game::UP, 0, 0) == bad, "zero dims invalid");
  expect(nextCell(bad, game::UP, 30, 30) == bad, "invalid cell stays");
}

inline void testLoadAndRestart() {
  game::State fresh{};
  expect(game::loadBuiltin(fresh, 0), "loadBuiltin slot 0");
  expect(fresh.pack == levels::packData(), "load stores pack pointer");
  expect(fresh.packSize == levels::packSize(), "load stores pack size");
  expect(fresh.levelCount == levels::slotCount(), "load stores level count");
  expect(fresh.slot == 0, "load stores slot");
  expect(fresh.aim == game::RIGHT, "load aim right");
  expect(fresh.cutCount == 0, "load cutCount 0");
  expect(fresh.msg == game::MSG_NONE && fresh.msgArg == 0, "load msg cleared");
  expect(!fresh.won && fresh.previewCount == 0, "load clear won/preview");
  expect(fresh.energy == fresh.energyMax, "load energy max");
  expect(fresh.energyMax == levels::energy(0), "load uses pack energy");

  game::State dirty = fresh;
  dirty.energy = 1;
  dirty.pos = fresh.cells > 5 ? 5 : fresh.pos;
  dirty.aim = game::LEFT;
  dirty.cutCount = 3;
  dirty.cuts[0] = 123;
  dirty.gemsLeft = 0;
  dirty.won = true;
  dirty.msg = game::MSG_COLLECT_ALL;
  dirty.msgArg = 7;
  dirty.previewCount = 9;
  dirty.board[0] = levels::STONE;
  expect(game::restart(dirty), "restart succeeds");
  expect(dirty.width == fresh.width && dirty.height == fresh.height &&
             dirty.cells == fresh.cells,
         "restart dimensions");
  expect(dirty.pos == fresh.pos && dirty.energy == fresh.energy &&
             dirty.energyMax == fresh.energyMax && dirty.aim == fresh.aim,
         "restart position/energy/aim");
  expect(dirty.cutCount == 0 && dirty.msg == game::MSG_NONE &&
             dirty.msgArg == 0 && !dirty.won && dirty.previewCount == 0 &&
             dirty.gemsLeft == fresh.gemsLeft,
         "restart resets fields");
  expect(boardsEqual(dirty, fresh), "restart board");
  expect(dirty.pack == fresh.pack && dirty.packSize == fresh.packSize &&
             dirty.levelCount == fresh.levelCount &&
             dirty.slot == fresh.slot,
         "restart keeps pack identity");

  game::State rejected{};
  expect(!game::loadBuiltin(rejected, 250), "loadBuiltin rejects slot 250");
  expect(!game::loadBuiltin(rejected, 255), "loadBuiltin rejects slot 255");
  expect(!game::loadBuiltin(rejected, 256), "loadBuiltin rejects slot 256");
  expect(!game::load(rejected, nullptr, 0, 0, 0), "load rejects null pack");
  const uint8_t tiny[2] = {0, 0};
  expect(!game::load(rejected, tiny, 2, 1, 0),
         "load rejects truncated offset table");
  expect(!game::restart(rejected) || rejected.pack != nullptr,
         "restart honors stored pack pointer");
}

inline void testCutCapacity() {
  std::string row0 = "@";
  row0 += std::string(254, 'd');
  std::string row1 = ">";
  row1 += std::string(253, '#');
  row1 += "s";
  const std::string cells = row0 + row1;
  std::vector<uint8_t> pack =
      makeSinglePack(cells, 255, 2, 254, "cap254");
  game::State state{};
  expect(game::load(state, pack.data(),
                    static_cast<uint16_t>(pack.size()), 1, 0),
         "cap254 load");
  expect(state.width == 255 && state.height == 2 && state.cells == 510,
         "cap254 dimensions");
  expect(state.energy == 254 && state.gemsLeft == 1, "cap254 initial fields");

  for (int i = 0; i < 254; ++i) {
    game::pressA(state);
    if (i == 0 || i == 253) {
      expect(state.cutCount == static_cast<uint8_t>(i + 1),
             "cap254 recorded " + std::to_string(i + 1));
    }
  }
  expect(state.cutCount == game::MAX_CUTS, "cap254 full history");
  expect(state.energy == 0, "cap254 energy spent");
  expect(state.pos == 254, "cap254 final position");
  expect(state.gemsLeft == 1 && !state.won, "cap254 gems/won untouched");
  expect(state.cuts[0] == game::packedCut(0, game::RIGHT),
         "cap254 first cut packed");
  expect(state.cuts[253] == game::packedCut(253, game::RIGHT),
         "cap254 last cut packed");
  expect(state.board[0] == levels::TUNNEL &&
             state.board[1] == levels::TUNNEL &&
             state.board[254] == levels::TUNNEL &&
             state.board[255] == levels::EXIT &&
             state.board[509] == levels::SAPPHIRE,
         "cap254 board after cuts");

  game::pressDir(state, game::DOWN);
  expect(state.pos == 254 && state.aim == game::DOWN,
         "cap254 aim down at overflow target");
  game::pressA(state);
  expect(state.msg == game::MSG_NEED_ENERGY && state.msgArg == 1,
         "cap254 overflow strike rejected with message");
  expect(state.cutCount == game::MAX_CUTS, "cap254 overflow not appended");
  expect(state.pos == 254 && state.energy == 0,
         "cap254 overflow leaves state");

  uint16_t recorded[game::MAX_CUTS];
  for (int i = 0; i < game::MAX_CUTS; ++i) recorded[i] = state.cuts[i];

  for (int n = 254; n >= 1; --n) {
    const bool ok = game::undo(state);
    const std::string tag = "cap254 undo " + std::to_string(n);
    expect(ok, tag + " returns true");
    expect(state.cutCount == static_cast<uint8_t>(n - 1),
           tag + " cutCount");
    expect(state.energy == static_cast<uint8_t>(254 - (n - 1)),
           tag + " energy recomputed");
    expect(state.pos == static_cast<uint16_t>(n - 1), tag + " position");
    expect(state.aim == game::RIGHT, tag + " aim restored");
    expect(!state.won && state.msg == game::MSG_NONE &&
               state.msgArg == 0 && state.previewCount == 0,
           tag + " transient cleared");
    expect(state.gemsLeft == 1, tag + " gems recounted");
    bool boardOk = state.board[0] == levels::TUNNEL;
    for (int i = 1; i <= 254 && boardOk; ++i) {
      const uint8_t want = i < n ? levels::TUNNEL : levels::DIRT;
      if (state.board[i] != want) boardOk = false;
    }
    expect(boardOk, tag + " board replay");
    expect(state.board[255] == levels::EXIT &&
               state.board[509] == levels::SAPPHIRE,
           tag + " untouched lower row");
    bool cutsOk = true;
    for (int i = 0; i < game::MAX_CUTS && cutsOk; ++i) {
      if (state.cuts[i] != recorded[i]) cutsOk = false;
    }
    expect(cutsOk, tag + " history not overwritten during replay");
  }
  expect(state.cutCount == 0 && state.energy == 254 && state.pos == 0 &&
             state.aim == game::RIGHT && state.gemsLeft == 1,
         "cap254 full undo restored start");
  expect(!game::undo(state), "cap254 empty undo returns false");
  expect(state.msg == game::MSG_NO_CUTS && state.msgArg == 0,
         "cap254 empty undo message");
  expect(state.cutCount == 0 && state.energy == 254 && state.pos == 0,
         "cap254 empty undo leaves state");
}

inline void testFixture() {
  const std::string path = locateFixture();
  expect(!path.empty(), "coreward_traces.txt fixture not found");
  if (path.empty()) return;
  std::ifstream input(path.c_str());
  expect(input.good(), "coreward_traces.txt opens");
  if (!input.good()) return;

  static const char* expectedSynthNames[] = {
      "free_walk_zero_energy", "bedrock",        "unaffordable",
      "first_pulse_direction", "ruby_edge_wrap", "boundary_255_256",
      "board_900",             "undo_branch",    "retry_restart",
      "rejected_no_history",
  };
  const int expectedSynthCount = 10;
  bool slotSeen[42] = {};
  bool synthSeen[10] = {};

  enum Kind { NONE, LEVEL, SYNTH };
  Kind kind = NONE;
  int slot = -1;
  int width = 0;
  int height = 0;
  int energy = 0;
  bool headerOk = false;
  bool loaded = false;
  bool haveBoard = false;
  bool haveState = false;
  bool sectionWon = false;
  int sectionSteps = 0;
  std::string boardRows;
  std::string label;
  std::vector<uint8_t> synthPack;
  game::State state{};
  game::State beforeStep{};

  auto finalizeSection = [&]() {
    if (kind == LEVEL) {
      if (loaded && haveState) {
        expect(sectionWon, label + " final won");
      } else {
        expect(false, label + " incomplete level section");
      }
    } else if (kind == SYNTH) {
      if (!loaded || !haveState || !haveBoard) {
        expect(false, label + " incomplete synthetic section");
      }
    }
    kind = NONE;
  };

  std::string line;
  while (std::getline(input, line)) {
    if (line.empty() || line[0] == '#') continue;
    std::istringstream fields(line);
    std::string tag;
    fields >> tag;
    if (tag == "LEVEL" || tag == "SYNTH") {
      finalizeSection();
      haveBoard = false;
      haveState = false;
      loaded = false;
      sectionWon = false;
      sectionSteps = 0;
      boardRows.clear();
      synthPack.clear();
      if (tag == "LEVEL") {
        kind = LEVEL;
        if (!(fields >> slot >> width >> height >> energy)) {
          expect(false, "malformed LEVEL header: " + line);
          headerOk = false;
          continue;
        }
        label = "slot " + std::to_string(slot);
        headerOk = slot >= 0 && slot < 42 && width >= 1 &&
                   width <= 255 && height >= 1 && height <= 255 &&
                   width * height <= 900 && energy >= 1 &&
                   energy <= 254;
        expect(headerOk, label + " header ranges");
        if (slot >= 0 && slot < 42) {
          expect(!slotSeen[slot], label + " duplicate slot");
          slotSeen[slot] = true;
        }
        fixtureLevels++;
      } else {
        kind = SYNTH;
        std::string name;
        if (!(fields >> name >> width >> height >> energy)) {
          expect(false, "malformed SYNTH header: " + line);
          headerOk = false;
          continue;
        }
        label = "synth " + name;
        headerOk = width >= 1 && width <= 255 && height >= 1 &&
                   height <= 255 && width * height <= 900 &&
                   energy >= 1 && energy <= 254;
        expect(headerOk, label + " header ranges");
        int nameIndex = -1;
        for (int i = 0; i < expectedSynthCount; ++i) {
          if (name == expectedSynthNames[i]) nameIndex = i;
        }
        expect(nameIndex >= 0, label + " known synthetic name");
        if (nameIndex >= 0) {
          expect(!synthSeen[nameIndex], label + " duplicate synthetic");
          synthSeen[nameIndex] = true;
        }
        fixtureSynth++;
      }
    } else if (tag == "BOARD") {
      std::string rows;
      if (!(fields >> rows)) {
        expect(false, label + " malformed BOARD line");
        continue;
      }
      boardRows = rows;
      haveBoard = true;
      const int expectedCells = width * height;
      expect(headerOk && static_cast<int>(boardRows.size()) == expectedCells,
             label + " BOARD length");
      if (!headerOk) continue;
      if (kind == SYNTH) {
        synthPack = makeSinglePack(boardRows, width, height, energy, label);
        loaded = game::load(state, synthPack.data(),
                            static_cast<uint16_t>(synthPack.size()), 1, 0);
        expect(loaded, label + " synthetic pack load");
      } else if (kind == LEVEL) {
        loaded = game::loadBuiltin(state, static_cast<uint16_t>(slot));
        expect(loaded, label + " loadBuiltin");
      } else {
        expect(false, label + " BOARD outside section");
      }
    } else if (tag == "I") {
      ExpectedState expected;
      expect(parseExpected(fields, expected), label + " parse I line");
      expect(loaded && haveBoard, label + " loaded before I");
      if (loaded && haveBoard) {
        compareState(state, expected, width, height, energy,
                     label + " initial");
        expect(state.previewCount == 0, label + " initial previewCount zero");
        checkPreviewConsistency(state, label + " initial");
        haveState = true;
      }
    } else if (tag == "S") {
      std::string action;
      expect(static_cast<bool>(fields >> action), label + " parse S action");
      ExpectedState expected;
      expect(parseExpected(fields, expected), label + " parse S state");
      if (!haveState || action.size() != 1) {
        expect(false, label + " S before initial state");
        continue;
      }
      const std::string stepLabel =
          label + " step " + std::to_string(sectionSteps);
      // The reference traces unwind every cut after the exit step. Test
      // that branch from just before entering the exit, while undo is legal.
      if (state.won && action[0] == 'B') {
        expect(!game::undo(state) && state.won, stepLabel + " solved undo blocked");
        state = beforeStep;
      }
      beforeStep = state;
      checkPreviewConsistency(state, stepLabel);
      if (applyAction(state, action[0], stepLabel)) {
        compareState(state, expected, width, height, energy, stepLabel);
        sectionSteps++;
        if (kind == LEVEL) {
          if (state.won && !sectionWon) {
            sectionWon = true;
            expect(!game::undo(state), label + " solved level rejects undo");
            compareState(state, expected, width, height, energy, stepLabel);
            expect(state.gemsLeft == 0, label + " final gemsLeft zero");
            bool gemsRemain = false;
            for (uint16_t i = 0; i < state.cells; ++i) {
              if (game::isGem(state.board[i])) {
                gemsRemain = true;
                break;
              }
            }
            expect(!gemsRemain, label + " final board has no gems");
          }
          if (action[0] == 'B') {
            undoSteps++;
          } else {
            routeSteps++;
          }
        } else if (kind == SYNTH) {
          synthSteps++;
        }
      }
    } else {
      expect(false, "unknown fixture line: " + line);
    }
  }
  finalizeSection();

  expect(fixtureLevels == 42, "fixture has 42 levels");
  expect(fixtureSynth == expectedSynthCount,
         "fixture has " + std::to_string(expectedSynthCount) + " synthetics");
  expect(undoSteps == 237, "fixture has 237 route undo steps");
  for (int i = 0; i < 42; ++i) {
    expect(slotSeen[i], "fixture missing slot " + std::to_string(i));
  }
  for (int i = 0; i < expectedSynthCount; ++i) {
    expect(synthSeen[i],
           std::string("fixture missing synthetic ") +
               expectedSynthNames[i]);
  }
}

}  // namespace detail

inline int run() {
  detail::checks = 0;
  detail::failures = 0;
  detail::fixtureLevels = 0;
  detail::fixtureSynth = 0;
  detail::routeSteps = 0;
  detail::undoSteps = 0;
  detail::synthSteps = 0;
  detail::testConstantsAndLayout();
  detail::testMappingsAndPackedCut();
  detail::testNextCell();
  detail::testLoadAndRestart();
  detail::testCutCapacity();
  detail::testFixture();
  std::cout << "game_tests: " << detail::checks << " checks, "
            << detail::failures << " failures (sizeof(game::State)="
            << sizeof(game::State) << ", levels=" << detail::fixtureLevels
            << ", synthetics=" << detail::fixtureSynth
            << ", routeSteps=" << detail::routeSteps
            << ", synthSteps=" << detail::synthSteps
            << ", undoSteps=" << detail::undoSteps
            << ", fixtureSteps="
            << detail::routeSteps + detail::undoSteps + detail::synthSteps
            << ")\n";
  return detail::failures;
}

}  // namespace game_tests
