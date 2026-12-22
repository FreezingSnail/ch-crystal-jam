#pragma once

#include <cstdint>

#include "levels_data.hpp"

namespace levels {

constexpr uint8_t PACK_VERSION = 2;
// Normal cartridges read only the generated pack. The host and stress
// builds also accept arbitrary test fixtures and exercise the format limits.
#if (defined(ARDUINO) && !defined(CH_STRESS_PACK)) || defined(CH_BUILTIN_ONLY)
constexpr bool BUILTIN_ONLY = true;
#else
constexpr bool BUILTIN_ONLY = false;
#endif
constexpr uint16_t MAX_CELLS = BUILTIN_ONLY ? builtin::MAX_BOARD_CELLS : 900;

enum Tile : uint8_t {
  START = 0,
  EXIT = 1,
  DIRT = 2,
  BEDROCK = 3,
  SAPPHIRE = 4,
  RUBY = 5,
  EMERALD = 6,
  AMETHYST = 7,
  TUNNEL = 8,
  BASALT = 9,
  STONE = 10,
  TOPAZ = 11, QUARTZ = 12, AQUAMARINE = 13,
};

struct Info {
  uint8_t width = 0;
  uint8_t height = 0;
  uint8_t energy = 0;
  uint16_t cells = 0;
  uint16_t start = 0;
};

namespace detail {

inline uint16_t readU16(const uint8_t* p) {
  return static_cast<uint16_t>(static_cast<uint16_t>(p[0]) |
                               (static_cast<uint16_t>(p[1]) << 8));
}

#if defined(__GNUC__)
#define LEVELS_ALWAYS_INLINE inline __attribute__((always_inline))
#else
#define LEVELS_ALWAYS_INLINE inline
#endif

class BitReader {
 public:
  BitReader(const uint8_t* data, uint32_t bytes)
      : next_(data), totalBits_(bytes * 8u),
        position_(0), buffer_(0), bits_(0) {}

  LEVELS_ALWAYS_INLINE bool read(uint8_t count, uint8_t& out) {
    if (count == 0) {
      out = 0;
      return true;
    }
    if (!BUILTIN_ONLY && count > totalBits_ - position_) return false;
    // Every request is at most eight bits, so a single refill suffices.
    if (bits_ < count) {
      const uint32_t byte = *next_++;
      buffer_ = (buffer_ << 8) | byte;
      bits_ += 8u;
    }
    bits_ -= count;
    const uint32_t mask = (1u << count) - 1u;
    out = static_cast<uint8_t>((buffer_ >> bits_) & mask);
    position_ += count;
    return true;
  }

  uint32_t position() const { return position_; }
  uint32_t totalBits() const { return totalBits_; }

 private:
  const uint8_t* next_;
  uint32_t totalBits_;
  uint32_t position_;
  uint32_t buffer_;
  uint32_t bits_;
};

#undef LEVELS_ALWAYS_INLINE

} // namespace detail

// V2 packs start with 0xc2 and a count. A zero length byte escapes
// to a 16-bit payload length plus explicit width, height and energy.
inline const uint8_t* record(const uint8_t* pack, uint16_t size, uint16_t count,
                             uint16_t slot, uint16_t& length) {
  if (BUILTIN_ONLY && builtin::SHORT_RECORDS) {
    const uint8_t* p = pack + 2;
    while (slot--) p += 2 + *p;
    length = 2 + *p;
    return p;
  }
  if (!pack || size < 2 || pack[0] != 0xc2 || pack[1] != count ||
      count > 250 || slot >= count) return nullptr;
  unsigned pos = 2;
  for (unsigned i=0; i<=slot; ++i) {
    if (pos+2 > size) return nullptr;
    const auto* p = pack+pos;
    if (!p[0] && pos+6 > size) return nullptr;
    const unsigned n = p[0] ? 2u+p[0] : 6u+detail::readU16(p+1);
    pos += n;
    if (pos > size) return nullptr;
    if (i == slot) {
      if (i+1 == count && pos != size) return nullptr;
      length = n;
      return p;
    }
  }
  return nullptr;
}

inline bool unpack(const uint8_t* p, uint16_t length, uint8_t* board,
                   uint16_t capacity, Info& info) {
  constexpr uint8_t shapes[][2] = {{9,8},{10,8},{10,9},{11,9},{12,9},{13,10}};
  constexpr uint8_t other[] = {DIRT,RUBY,EMERALD,AMETHYST,SAPPHIRE,TUNNEL,
                              START,EXIT,TOPAZ,QUARTZ,AQUAMARINE,BEDROCK};
  const unsigned shape = p[1] >> 4;
  const bool compact = (BUILTIN_ONLY && builtin::SHORT_RECORDS) || p[0];
  if (!BUILTIN_ONLY && compact && shape >= 6) return false;
  const unsigned w = compact ? shapes[shape][0] : p[3];
  const unsigned h = compact ? shapes[shape][1] : p[4];
  const unsigned energy = compact ? p[1]&15 : p[5];
  if (!BUILTIN_ONLY && (!w || !h || !energy || energy>254 || w*h>MAX_CELLS ||
      (board && capacity<w*h))) return false;
  const unsigned header = compact ? 2 : 6;
  detail::BitReader reader(p+header,length-header);
  unsigned starts=0, exits=0, gems=0;
  uint16_t start=0;
  for (unsigned i=0; i<w*h; ++i) {
    uint8_t bit, tile;
    if (!reader.read(1,bit)) return false;
    if (!bit) tile=BASALT;
    else {
      if (!reader.read(1,bit)) return false;
      if (!bit) tile=STONE;
      else {
        uint8_t code;
        if (!reader.read(3,code)) return false;
        if (code>=4) {
          if (!reader.read(1,bit)) return false;
          code=2*code-4+bit;
        }
        tile=other[code];
      }
    }
    if (tile==START) { ++starts; start=i; tile=TUNNEL; }
    else if (tile==EXIT) ++exits;
    else if ((tile>=SAPPHIRE && tile<=AMETHYST) || tile>=TOPAZ) ++gems;
    if (board) board[i]=tile;
  }
  const unsigned padding=reader.totalBits()-reader.position();
  uint8_t pad;
  if (!BUILTIN_ONLY && (starts!=1 || exits!=1 || !gems || padding>7 ||
      !reader.read(padding,pad) || pad)) return false;
  info.width=w; info.height=h; info.energy=energy; info.cells=w*h; info.start=start;
  return true;
}

inline bool decode(const uint8_t* pack, uint16_t packSize,
                   uint16_t levelCount, uint16_t slot, uint8_t* board,
                   uint16_t capacity, Info& info) {
  info = {};
  if (!board) return false;
  uint16_t length=0;
  const auto* p=record(pack,packSize,levelCount,slot,length);
  return p && unpack(p,length,board,capacity,info);
}

inline bool decode(uint16_t slot, uint8_t* board, uint16_t capacity,
                   Info& info) {
  return decode(builtin::PACK, builtin::PACK_SIZE, builtin::PACK_LEVEL_COUNT,
                slot, board, capacity, info);
}

inline const uint8_t* recordData(uint16_t slot, uint16_t* length) {
  uint16_t n=0;
  const auto* data=record(builtin::PACK,builtin::PACK_SIZE,builtin::PACK_LEVEL_COUNT,slot,n);
  if (length) *length=n;
  return data;
}

inline bool infoFor(uint16_t slot, Info& info) {
  info={};
  uint16_t length=0;
  const auto* p=recordData(slot,&length);
  return p && unpack(p,length,nullptr,0,info);
}

inline uint16_t slotCount() { return builtin::PACK_LEVEL_COUNT; }

inline uint16_t packSize() { return builtin::PACK_SIZE; }

enum SlotLabel : uint8_t {
  LABEL_LESSON = 0,
  LABEL_MEDIUM = 1,
  LABEL_EXPERT = 2,
  LABEL_STORY = 3,
  LABEL_BONUS = 4,
};

inline uint16_t storyCount() { return builtin::STORY_COUNT; }

inline uint8_t storySlot(uint16_t index) {
  if (index >= builtin::STORY_COUNT) return 0xFF;
  return builtin::STORY_SLOTS[index];
}

inline uint16_t bonusCount() { return builtin::BONUS_COUNT; }

inline uint8_t bonusSlot(uint16_t index) {
  if (index >= builtin::BONUS_COUNT) return 0xFF;
  return builtin::BONUS_SLOTS[index];
}

inline uint8_t slotLabel(uint16_t slot) {
  if (slot >= builtin::PACK_LEVEL_COUNT) return LABEL_LESSON;
  return builtin::SLOT_LABEL[slot];
}

inline uint8_t slotLabelNumber(uint16_t slot) {
  if (slot >= builtin::PACK_LEVEL_COUNT) return 0;
  return builtin::SLOT_LABEL_NUMBER[slot];
}

inline uint8_t energy(uint16_t slot) {
  Info info;
  return infoFor(slot,info) ? info.energy : 0;
}

inline const uint8_t* packData() { return builtin::PACK; }

} // namespace levels
