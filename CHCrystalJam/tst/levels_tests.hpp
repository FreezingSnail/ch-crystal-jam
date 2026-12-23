#pragma once

#include <cstdint>
#include <fstream>
#include <iostream>
#include <sstream>
#include <string>
#include <vector>

#include "levels.hpp"
#include "fixture_pack.hpp"
#include "stress_pack.hpp"

namespace levels_tests {
namespace detail {

inline int checks = 0;
inline int failures = 0;

inline void expect(bool condition, const std::string& message) {
  checks++;
  if (!condition) {
    failures++;
    std::cout << "FAIL " << message << "\n";
  }
}

using fixture_pack::makePack;
using fixture_pack::makeRecord;
using fixture_pack::singlePack;

inline uint8_t expectedTileForSymbol(char symbol) {
  switch (symbol) {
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
    case 't': return levels::TOPAZ;
    case 'q': return levels::QUARTZ;
    case 'w': return levels::AQUAMARINE;
    case '.':
      return levels::TUNNEL;
    case '+':
      return levels::BASALT;
    case 'o':
      return levels::STONE;
    default:
      return 0xff;
  }
}

inline bool decodeFails(const std::vector<uint8_t>& pack,
                        uint16_t slot, const std::string& label,
                        uint16_t levelCount = 1) {
  uint8_t board[levels::MAX_CELLS];
  levels::Info info;
  info.width = 99;
  const bool ok = levels::decode(
      pack.data(), static_cast<uint16_t>(pack.size()), levelCount,
      slot, board, static_cast<uint16_t>(sizeof(board)), info);
  if (ok) {
    expect(false, label + " unexpectedly decoded");
    return false;
  }
  expect(info.width == 0 && info.height == 0 && info.cells == 0 &&
             info.start == 0,
         label + " left stale info");
  return true;
}

inline std::string locateFixture() {
  const std::string sourcePath = __FILE__;
  const size_t slash = sourcePath.find_last_of("/\\");
  if (slash != std::string::npos) {
    const std::string beside = sourcePath.substr(0, slash + 1) +
                               "levels_expected.txt";
    std::ifstream probe(beside.c_str());
    if (probe.good()) return beside;
  }
  const char* fallbacks[] = {
      "tst/levels_expected.txt",
      "CHCrystalJam/tst/levels_expected.txt",
      "levels_expected.txt",
  };
  for (const char* fallback : fallbacks) {
    std::ifstream probe(fallback);
    if (probe.good()) return fallback;
  }
  return "";
}

inline void testBuiltInPack() {
  expect(levels::PACK_VERSION == 2, "PACK_VERSION must be 2");
  expect(levels::builtin::PACK_VERSION == 2,
         "generated pack version must be 2");
  expect(levels::MAX_CELLS == 900, "MAX_CELLS must be 900");
  expect(levels::slotCount() == 250, "slotCount must be 250");
  expect(levels::builtin::PACK_LEVEL_COUNT == 250,
         "generated level count must be 250");
  expect(levels::packSize() == 6556, "packSize must be 6556");
  expect(levels::builtin::PACK_SIZE == 6556,
         "generated pack size must be 6556");
  expect(levels::packData() != nullptr, "packData must be non-null");
  expect(levels::recordData(250, nullptr) == nullptr,
         "recordData rejects slot 250");
  expect(levels::energy(250) == 0, "energy rejects slot 250");
  expect(levels::packData()[0] == 0xc2 && levels::packData()[1] == 250, "device v2 header");
  uint16_t lastLength = 0;
  const auto* last = levels::recordData(249, &lastLength);
  expect(last && last+lastLength == levels::packData()+levels::packSize(), "last record end");

  expect(levels::storyCount() == 12, "storyCount must be 12");
  expect(levels::bonusCount() == 238, "bonusCount must be 238");
  expect(levels::storyCount() + levels::bonusCount() ==
             levels::slotCount(),
         "collections cover active slots");
  for (uint16_t i = 0; i < 12; ++i) {
    expect(levels::storySlot(i) == i, "baseline story slot order");
  }
  for (uint16_t i = 0; i < 238; ++i) {
    expect(levels::bonusSlot(i) == 12 + i, "baseline bonus slot order");
  }
  expect(levels::storySlot(12) == 0xFF, "storySlot out of range sentinel");
  expect(levels::bonusSlot(238) == 0xFF, "bonusSlot out of range sentinel");
  for (uint16_t slot = 0; slot < 250; ++slot) {
    const uint8_t expectedLabel =
        slot < 12 ? levels::LABEL_LESSON
                 : (slot < 26 ? levels::LABEL_MEDIUM : slot < 42 ? levels::LABEL_EXPERT : levels::LABEL_BONUS);
    const uint8_t expectedNumber =
        slot < 12 ? static_cast<uint8_t>(slot + 1)
                 : (slot < 26 ? static_cast<uint8_t>(slot - 11)
                              : static_cast<uint8_t>(slot < 42 ? slot - 25 : slot - 41));
    expect(levels::slotLabel(slot) == expectedLabel,
           "baseline slot label for slot " + std::to_string(slot));
    expect(levels::slotLabelNumber(slot) == expectedNumber,
           "baseline slot label number for slot " + std::to_string(slot));
  }
  expect(levels::slotLabel(250) == levels::LABEL_LESSON,
         "slotLabel out of range is safe");
  expect(levels::slotLabelNumber(250) == 0,
         "slotLabelNumber out of range is zero");
}

inline void testExpectedFixture() {
  const std::string path = locateFixture();
  expect(!path.empty(), "levels_expected.txt fixture not found");
  if (path.empty()) return;
  std::ifstream input(path.c_str());
  expect(input.good(), "levels_expected.txt opens");
  if (!input.good()) return;

  bool seen[250] = {};
  int lineCount = 0;
  std::string line;
  uint8_t board[levels::MAX_CELLS];
  while (std::getline(input, line)) {
    if (line.empty() || line[0] == '#') continue;
    std::istringstream fields(line);
    int slot = -1, width = -1, height = -1, energy = -1, start = -1;
    std::string tiles;
    if (!(fields >> slot >> width >> height >> energy >> start >> tiles)) {
      expect(false, "malformed expected fixture line: " + line);
      continue;
    }
    const std::string label = "expected slot " + std::to_string(slot);
    expect(slot >= 0 && slot < 250, label + " slot range");
    if (slot < 0 || slot >= 250) continue;
    expect(!seen[slot], label + " duplicate");
    seen[slot] = true;
    lineCount++;

    for (size_t i = 0; i < sizeof(board); ++i) board[i] = 0xa5;
    levels::Info info;
    const bool ok = levels::decode(
        static_cast<uint16_t>(slot), board,
        static_cast<uint16_t>(sizeof(board)), info);
    expect(ok, label + " decode succeeds");
    if (!ok) continue;
    expect(info.width == width, label + " width");
    expect(info.height == height, label + " height");
    expect(info.energy == energy, label + " energy");
    expect(info.cells == static_cast<uint16_t>(width * height),
           label + " cells");
    expect(info.start == start, label + " start index");
    expect(static_cast<int>(tiles.size()) == width * height,
           label + " fixture tile count");
    expect(static_cast<size_t>(width * height) <= sizeof(board),
           label + " fixture dimensions");
    if (static_cast<int>(tiles.size()) != width * height) continue;

    bool boardMatches = true;
    for (size_t cell = 0; cell < tiles.size(); ++cell) {
      const uint8_t expected = expectedTileForSymbol(tiles[cell]);
      if (expected == 0xff || board[cell] != expected) {
        boardMatches = false;
        break;
      }
    }
    expect(boardMatches, label + " decoded board matches fixture");
    expect(board[static_cast<size_t>(start)] == levels::TUNNEL,
           label + " start tile replaced with TUNNEL");
    if (tiles.size() < sizeof(board)) {
      expect(board[tiles.size()] == 0xa5,
             label + " no writes beyond board cells");
    }
    expect(levels::energy(static_cast<uint16_t>(slot)) ==
               static_cast<uint8_t>(energy),
           label + " energy() matches");

    levels::Info headerInfo;
    expect(levels::infoFor(static_cast<uint16_t>(slot), headerInfo),
           label + " infoFor succeeds");
    expect(headerInfo.width == info.width &&
               headerInfo.height == info.height &&
               headerInfo.energy == info.energy &&
               headerInfo.cells == info.cells &&
               headerInfo.start == info.start,
           label + " infoFor matches decode");

    uint16_t recordLength = 0;
    const uint8_t* record =
        levels::recordData(static_cast<uint16_t>(slot), &recordLength);
    expect(record != nullptr && recordLength >= 3,
           label + " recordData exposes record");
  }
  expect(lineCount == 250, "expected fixture has 250 levels");
  for (int slot = 0; slot < 250; ++slot) {
    expect(seen[slot], "expected fixture missing slot " +
                           std::to_string(slot));
  }
  levels::Info missing;
  expect(!levels::decode(250, board, levels::MAX_CELLS, missing),
         "decode rejects slot 250");
  expect(!levels::infoFor(250, missing), "infoFor rejects slot 250");
}

inline void testMalformedFraming() {
  const std::vector<uint8_t> recA = makeRecord(1, 3, 5, "@s>");
  const std::vector<uint8_t> recB = makeRecord(1, 3, 2, "@r>");
  uint8_t board[levels::MAX_CELLS];
  levels::Info info;
  const std::vector<uint8_t> valid = makePack({recA, recB});
  expect(levels::decode(valid.data(), static_cast<uint16_t>(valid.size()),
                        2, 0, board, levels::MAX_CELLS, info),
         "synthetic two-record pack decodes slot 0");
  expect(levels::decode(valid.data(), static_cast<uint16_t>(valid.size()),
                        2, 1, board, levels::MAX_CELLS, info),
         "synthetic two-record pack decodes slot 1");
  expect(!levels::decode(valid.data(), static_cast<uint16_t>(valid.size()),
                         2, 2, board, levels::MAX_CELLS, info),
         "synthetic pack rejects slot 2");

  auto bad = valid;
  bad[0] = 0;
  decodeFails(bad, 0, "obsolete pack format", 2);
  decodeFails(valid, 0, "wrong level count", 1);
  for (auto length : {0, 1, 2, 4, 255}) {
    bad = valid;
    bad[3] = static_cast<uint8_t>(length);
    decodeFails(bad, 0, "invalid first record length", 2);
  }
  bad = valid;
  bad[4] = 255;
  decodeFails(bad, 1, "first record extends beyond pack", 2);
  for (size_t n = 0; n < valid.size(); ++n) {
    bad.assign(valid.begin(), valid.begin()+n);
    decodeFails(bad, 1, "truncated two-record pack", 2);
  }
  expect(!levels::decode(nullptr, 0, 0, 0, board, levels::MAX_CELLS, info),
         "null pack rejected");
  bad = valid;
  bad.push_back(0);
  decodeFails(bad, 1, "trailing byte outside record area", 2);
  // Extra zero byte inside the record (extra record bytes rejected).
  {
    std::vector<uint8_t> record = recA;
    record.push_back(0);
    const std::vector<uint8_t> pack = makePack({record});
    decodeFails(pack, 0, "extra zero byte in record");
  }
  // Record shorter than the three-byte header.
  {
    std::vector<uint8_t> pack = makePack({{1, 2}});
    decodeFails(pack, 0, "record shorter than header");
  }
  // Bitstream truncation: 2x2 header but only three tile encodings whose
  // 6+6+2 bits leave only two padding bits, not enough for three more cells.
  {
    const std::vector<uint8_t> record = makeRecord(2, 3, 5, "@so");
    const std::vector<uint8_t> pack = makePack({record});
    decodeFails(pack, 0, "bitstream truncation");
  }
  // Capacity checks and null board.
  {
    expect(!levels::decode(valid.data(),
                           static_cast<uint16_t>(valid.size()), 2, 0,
                           board, 2, info),
           "capacity below cells rejected");
    expect(!levels::decode(valid.data(),
                           static_cast<uint16_t>(valid.size()), 2, 0,
                           nullptr, levels::MAX_CELLS, info),
           "null board rejected");
  }
}

inline void testPaddingAndBedrock() {
  // 1x5 "@#s>." is 30 bits with two padding bits.
  const std::vector<uint8_t> record = makeRecord(1, 5, 4, "@#s>.");
  const std::vector<uint8_t> pack = makePack({record});
  uint8_t board[levels::MAX_CELLS];
  levels::Info info;
  expect(levels::decode(pack.data(), static_cast<uint16_t>(pack.size()),
                        1, 0, board, levels::MAX_CELLS, info),
         "valid odd-bit padding with bedrock accepted");
  if (info.cells == 5) {
    expect(board[0] == levels::TUNNEL, "bedrock fixture start is TUNNEL");
    expect(board[1] == levels::BEDROCK, "bedrock fixture tile");
    expect(board[2] == levels::SAPPHIRE, "bedrock fixture gem");
    expect(board[3] == levels::EXIT, "bedrock fixture exit");
    expect(board[4] == levels::TUNNEL, "bedrock fixture tunnel");
    expect(info.start == 0, "bedrock fixture start index");
  }

  // Flip a padding bit in the final byte.
  {
    std::vector<uint8_t> bad = record;
    bad.back() = static_cast<uint8_t>(bad.back() | 0x01);
    const std::vector<uint8_t> badPack = makePack({bad});
    decodeFails(badPack, 0, "nonzero padding bit");
  }
  // @s> is 18 bits with six zero padding bits; corrupt each padding bit.
  const std::vector<uint8_t> shortRecord = makeRecord(1, 3, 5, "@s>");
  for (uint8_t bit = 0; bit < 6; ++bit) {
    std::vector<uint8_t> bad = shortRecord;
    bad.back() =
        static_cast<uint8_t>(bad.back() | (1u << bit));
    const std::vector<uint8_t> badPack = makePack({bad});
    decodeFails(badPack, 0,
                "nonzero padding bit " + std::to_string(bit));
  }
}

inline void testCountsAndMetadata() {
  // Start count: 0 or 2.
  {
    const std::vector<uint8_t> noStart = makeRecord(1, 3, 5, ">s.");
    decodeFails(singlePack(noStart), 0, "zero starts");
    const std::vector<uint8_t> twoStarts = makeRecord(1, 4, 5, "@@>s");
    decodeFails(singlePack(twoStarts), 0, "two starts");
  }
  // Exit count: 0 or 2.
  {
    const std::vector<uint8_t> noExit = makeRecord(1, 3, 5, "@s.");
    decodeFails(singlePack(noExit), 0, "zero exits");
    const std::vector<uint8_t> twoExits = makeRecord(1, 4, 5, "@>s>");
    decodeFails(singlePack(twoExits), 0, "two exits");
  }
  // No gems.
  {
    const std::vector<uint8_t> noGem = makeRecord(1, 3, 5, "@>.");
    decodeFails(singlePack(noGem), 0, "no gems");
  }
  // Energy bounds.
  {
    const std::vector<uint8_t> zeroEnergy = makeRecord(1, 3, 0, "@s>");
    decodeFails(singlePack(zeroEnergy), 0, "energy 0");
    const std::vector<uint8_t> maxEnergy = makeRecord(1, 3, 255, "@s>");
    decodeFails(singlePack(maxEnergy), 0, "energy 255");
    const std::vector<uint8_t> minEnergy = makeRecord(1, 3, 1, "@s>");
    uint8_t board[levels::MAX_CELLS];
    levels::Info info;
    const std::vector<uint8_t> minPack = singlePack(minEnergy);
    expect(levels::decode(minPack.data(),
                          static_cast<uint16_t>(minPack.size()), 1, 0,
                          board, levels::MAX_CELLS, info),
           "energy 1 accepted");
    expect(info.energy == 1, "energy 1 reported");
    const std::vector<uint8_t> maxOk = makeRecord(1, 3, 254, "@s>");
    const std::vector<uint8_t> maxOkPack = singlePack(maxOk);
    expect(levels::decode(maxOkPack.data(),
                          static_cast<uint16_t>(maxOkPack.size()), 1, 0,
                          board, levels::MAX_CELLS, info),
           "energy 254 accepted");
    expect(info.energy == 254, "energy 254 reported");
  }
  // Dimensions zero and overflow.
  {
    const std::vector<uint8_t> zeroWidth = {0, 1, 5};
    decodeFails(singlePack(zeroWidth), 0, "zero width");
    const std::vector<uint8_t> zeroHeight = {1, 0, 5};
    decodeFails(singlePack(zeroHeight), 0, "zero height");
    const std::vector<uint8_t> maxDims = {255, 255, 5};
    decodeFails(singlePack(maxDims), 0, "255x255 overflow");
    const std::vector<uint8_t> cells901 = {17, 53, 5};
    decodeFails(singlePack(cells901), 0, "901 cells overflow");
    const std::vector<uint8_t> width255 = {255, 4, 5};
    decodeFails(singlePack(width255), 0, "255x4 overflow");
  }
  // 255 is the largest byte dimension; 256 is not representable in a byte.
  {
    std::string wide(255, '.');
    wide[0] = '@';
    wide[1] = 's';
    wide[254] = '>';
    const std::vector<uint8_t> wideRecord = makeRecord(255, 1, 5, wide);
    const std::vector<uint8_t> widePack = singlePack(wideRecord);
    uint8_t board[levels::MAX_CELLS];
    levels::Info info;
    expect(levels::decode(widePack.data(),
                          static_cast<uint16_t>(widePack.size()), 1, 0,
                          board, levels::MAX_CELLS, info),
           "255x1 record accepted");
    expect(info.width == 255 && info.height == 1 && info.cells == 255,
           "255x1 dimensions reported");
    expect(info.start == 0, "255x1 start index");

    const std::vector<uint8_t> tallRecord = makeRecord(1, 255, 5, wide);
    const std::vector<uint8_t> tallPack = singlePack(tallRecord);
    expect(levels::decode(tallPack.data(),
                          static_cast<uint16_t>(tallPack.size()), 1, 0,
                          board, levels::MAX_CELLS, info),
           "1x255 record accepted");
    expect(info.width == 1 && info.height == 255 && info.cells == 255,
           "1x255 dimensions reported");
  }
}

inline void test900CellBoundary() {
  std::string cells(900, '#');
  cells[0] = '@';
  cells[1] = 's';
  cells[899] = '>';
  const std::vector<uint8_t> record = makeRecord(30, 30, 254, cells);
  const std::vector<uint8_t> pack = makePack({record});
  uint8_t board[levels::MAX_CELLS];
  levels::Info info;
  const bool ok = levels::decode(
      pack.data(), static_cast<uint16_t>(pack.size()), 1, 0, board,
      levels::MAX_CELLS, info);
  expect(ok, "900-cell 30x30 record accepted");
  if (ok) {
    expect(info.width == 30 && info.height == 30,
           "900-cell dimensions");
    expect(info.cells == 900, "900-cell count");
    expect(info.start == 0, "900-cell start index");
    expect(info.energy == 254, "900-cell energy");
    expect(board[0] == levels::TUNNEL, "900-cell start becomes tunnel");
    expect(board[1] == levels::SAPPHIRE, "900-cell gem tile");
    expect(board[899] == levels::EXIT, "900-cell exit tile");
    bool allBedrock = true;
    for (size_t cell = 2; cell < 899; ++cell) {
      if (board[cell] != levels::BEDROCK) {
        allBedrock = false;
        break;
      }
    }
    expect(allBedrock, "900-cell bedrock fill");
  }
  // Same record into a smaller capacity must fail.
  expect(!levels::decode(pack.data(), static_cast<uint16_t>(pack.size()),
                         1, 0, board, 899, info),
         "900-cell record rejects capacity 899");
}

inline void testStressPack() {
  uint8_t board[levels::MAX_CELLS];
  levels::Info info;
  expect(stress_pack::PACK_VERSION == levels::PACK_VERSION, "stress pack format");
  for (uint16_t slot = 0; slot < stress_pack::PACK_LEVEL_COUNT; ++slot) {
    expect(levels::decode(stress_pack::PACK, stress_pack::PACK_SIZE,
                          stress_pack::PACK_LEVEL_COUNT, slot, board, sizeof board, info),
           "stress fixture decodes");
    expect(info.cells == 900 && board[info.start] == levels::TUNNEL,
           "stress fixture fills the board with a valid starting cell");
  }
}

inline void testCompact() {
  // @t> with an extended header and 6 padding bits.
  uint8_t pack[] = {0xc2,1,0,3,0,3,1,2,0xeb,0xce,0xc0};
  uint8_t board[3];
  levels::Info info;
  auto valid = [&]() { return levels::decode(pack, sizeof pack, 1, 0, board, 3, info); };
  expect(valid() && info.energy == 2 && board[1] == levels::TOPAZ, "compact extended record");
  for (unsigned i = 0; i < sizeof pack; ++i)
    expect(!levels::decode(pack, i, 1, 0, board, 3, info), "compact truncation");
  for (unsigned i : {0u,1u,3u,4u,5u,6u,7u,10u}) {
    const auto old = pack[i];
    pack[i] = i == 10 ? 0xc1 : 255;
    expect(!valid(), "compact malformed header or padding");
    pack[i] = old;
  }
  pack[2] = 7;
  pack[3] = 0x61;
  expect(!valid(), "compact unknown shape");
  pack[3] = 0x10;
  expect(!valid(), "compact zero energy");
}

} // namespace detail

inline int run() {
  detail::checks = 0;
  detail::failures = 0;
  detail::testCompact();
  detail::testStressPack();
  detail::testBuiltInPack();
  detail::testExpectedFixture();
  detail::testMalformedFraming();
  detail::testPaddingAndBedrock();
  detail::testCountsAndMetadata();
  detail::test900CellBoundary();
  std::cout << "levels_tests: " << detail::checks << " checks, "
            << detail::failures << " failures\n";
  return detail::failures;
}

} // namespace levels_tests
