#pragma once

#include <cstdint>

#include "levels_data.hpp"

namespace levels {

constexpr uint8_t PACK_VERSION = 2;
constexpr uint16_t MAX_CELLS = 900;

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

constexpr uint8_t TILE_FOR_ID[9] = {
    TUNNEL, // '@' start is replaced by a tunnel in the decoded board
    EXIT, DIRT, BEDROCK, SAPPHIRE, RUBY, EMERALD, AMETHYST, TUNNEL,
};

inline uint16_t readU16(const uint8_t* p) {
  return static_cast<uint16_t>(static_cast<uint16_t>(p[0]) |
                               (static_cast<uint16_t>(p[1]) << 8));
}

inline bool validateOffsets(const uint8_t* pack, uint16_t packSize,
                            uint16_t levelCount, uint32_t* areaStart,
                            uint32_t* areaLength) {
  if (pack == nullptr) return false;
  const uint32_t tableBytes =
      (static_cast<uint32_t>(levelCount) + 1u) * 2u;
  if (tableBytes > packSize) return false;
  const uint32_t start = tableBytes;
  const uint32_t length = static_cast<uint32_t>(packSize) - start;
  if (readU16(pack) != 0) return false;
  uint16_t previous = 0;
  for (uint32_t i = 1; i <= levelCount; ++i) {
    const uint16_t current = readU16(pack + i * 2u);
    if (current <= previous) return false;
    previous = current;
  }
  if (previous != length) return false;
  *areaStart = start;
  *areaLength = length;
  return true;
}

#if defined(__GNUC__)
#define LEVELS_ALWAYS_INLINE inline __attribute__((always_inline))
#else
#define LEVELS_ALWAYS_INLINE inline
#endif

class BitReader {
 public:
  BitReader(const uint8_t* data, uint32_t bytes)
      : next_(data), end_(data + bytes), totalBits_(bytes * 8u),
        position_(0), buffer_(0), bits_(0) {}

  LEVELS_ALWAYS_INLINE bool read(uint8_t count, uint8_t& out) {
    if (count == 0) {
      out = 0;
      return true;
    }
    if (count > 8) return false;
    if (static_cast<uint32_t>(count) > totalBits_ - position_) return false;
    while (bits_ < count) {
      const uint32_t byte = next_ < end_ ? static_cast<uint32_t>(*next_++) : 0u;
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
  const uint8_t* end_;
  uint32_t totalBits_;
  uint32_t position_;
  uint32_t buffer_;
  uint32_t bits_;
};

#undef LEVELS_ALWAYS_INLINE

inline bool parseRecord(const uint8_t* record, uint32_t recordLength,
                        uint8_t* board, uint16_t capacity, Info& info) {
  if (record == nullptr || recordLength < 3) return false;
  const uint8_t width = record[0];
  const uint8_t height = record[1];
  const uint8_t energy = record[2];
  if (width == 0 || height == 0) return false;
  if (energy < 1 || energy > 254) return false;
  const uint32_t cells = static_cast<uint32_t>(width) *
                         static_cast<uint32_t>(height);
  if (cells > MAX_CELLS) return false;
  if (board != nullptr) {
    if (capacity < cells) return false;
  } else if (capacity != 0) {
    return false;
  }
  const uint32_t tileBytes = recordLength - 3u;
  const uint8_t* bits = record + 3;
  BitReader reader(bits, tileBytes);
  uint16_t startIndex = 0;
  uint16_t startCount = 0;
  uint16_t exitCount = 0;
  uint16_t gemCount = 0;
  for (uint32_t cell = 0; cell < cells; ++cell) {
    uint8_t prefix = 0;
    if (!reader.read(1, prefix)) return false;
    uint8_t tile = 0;
    if (prefix == 0) {
      tile = BASALT;
    } else {
      uint8_t second = 0;
      if (!reader.read(1, second)) return false;
      if (second == 0) {
        tile = STONE;
      } else {
        uint8_t id = 0;
        if (!reader.read(5, id)) return false;
        if (id > 8) return false;
        if (id == 0) {
          startCount++;
          startIndex = static_cast<uint16_t>(cell);
        } else if (id == 1) {
          exitCount++;
        } else if (id >= 4 && id <= 7) {
          gemCount++;
        }
        tile = TILE_FOR_ID[id];
      }
    }
    if (board != nullptr) {
      board[cell] = tile;
    }
  }
  if (startCount != 1 || exitCount != 1 || gemCount == 0) return false;
  const uint32_t usedBits = reader.position();
  const uint32_t usedBytes = (usedBits + 7u) / 8u;
  if (usedBytes != tileBytes) return false;
  // Any remaining bits in the final byte must be zero padding.
  for (uint32_t bit = usedBits; bit < tileBytes * 8u; ++bit) {
    const uint8_t byte = bits[bit >> 3];
    if (((byte >> (7u - (bit & 7u))) & 1u) != 0) return false;
  }
  info.width = width;
  info.height = height;
  info.energy = energy;
  info.cells = static_cast<uint16_t>(cells);
  info.start = startIndex;
  return true;
}

} // namespace detail

inline bool decodeLegacy(const uint8_t* pack, uint16_t packSize,
                   uint16_t levelCount, uint16_t slot, uint8_t* board,
                   uint16_t capacity, Info& info) {
  info = Info{};
  if (slot >= levelCount) return false;
  uint32_t areaStart = 0;
  uint32_t areaLength = 0;
  if (!detail::validateOffsets(pack, packSize, levelCount, &areaStart,
                               &areaLength)) {
    return false;
  }
  const uint16_t startOffset = detail::readU16(pack + slot * 2u);
  const uint16_t endOffset = detail::readU16(pack + (slot + 1u) * 2u);
  if (startOffset > endOffset || endOffset > areaLength) return false;
  const uint32_t recordLength =
      static_cast<uint32_t>(endOffset) - static_cast<uint32_t>(startOffset);
  if (recordLength < 3) return false;
  const uint8_t* record =
      pack + areaStart + static_cast<uint32_t>(startOffset);
  Info parsed;
  if (board == nullptr) return false;
  if (!detail::parseRecord(record, recordLength, board, capacity, parsed)) {
    return false;
  }
  info = parsed;
  return true;
}

// V2 packs start with 0xc2 and a count. A zero length byte escapes
// to a 16-bit payload length plus explicit width, height and energy.
inline const uint8_t* record(const uint8_t* pack, uint16_t size, uint16_t count,
                             uint16_t slot, uint16_t& length) {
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
  if (p[0] && shape >= 6) return false;
  const unsigned w = p[0] ? shapes[shape][0] : p[3];
  const unsigned h = p[0] ? shapes[shape][1] : p[4];
  const unsigned energy = p[0] ? p[1]&15 : p[5];
  if (!w || !h || !energy || energy>254 || w*h>MAX_CELLS ||
      (board && capacity<w*h)) return false;
  const unsigned header = p[0] ? 2 : 6;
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
  if (starts!=1 || exits!=1 || !gems || padding>7 || !reader.read(padding,pad) || pad) return false;
  info.width=w; info.height=h; info.energy=energy; info.cells=w*h; info.start=start;
  return true;
}

inline bool decode(const uint8_t* pack, uint16_t packSize,
                   uint16_t levelCount, uint16_t slot, uint8_t* board,
                   uint16_t capacity, Info& info) {
  info = {};
  if (!board) return false;
#if !defined(ARDUINO) || defined(CH_STRESS_PACK)
  if (pack && packSize && pack[0]==0)
    return decodeLegacy(pack,packSize,levelCount,slot,board,capacity,info);
#endif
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
