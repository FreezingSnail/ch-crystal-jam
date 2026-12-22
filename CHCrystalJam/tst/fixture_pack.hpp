#pragma once
#include <cstdint>
#include <string>
#include <vector>

// Synthetic fixtures use the extended record form of device pack v2.
// Allow deliberately invalid dimensions and counts for decoder tests.
namespace fixture_pack {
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

inline std::vector<uint8_t> makeRecord(uint8_t width, uint8_t height,
                                       uint8_t energy, const std::string& cells) {
  const std::string symbols = "drgas.@>tqw#";
  BitWriter writer;
  for (char c : cells) {
    if (c == '+') writer.write(0, 1);
    else if (c == 'o') writer.write(2, 2);
    else {
      const auto id = symbols.find(c);
      if (id == std::string::npos) return {};
      writer.write(3, 2);
      writer.write(id < 4 ? id : id + 4, id < 4 ? 3 : 4);
    }
  }
  writer.finish();
  std::vector<uint8_t> record = {width, height, energy};
  record.insert(record.end(), writer.bytes.begin(), writer.bytes.end());
  return record;
}

inline std::vector<uint8_t> makePack(const std::vector<std::vector<uint8_t>>& records) {
  std::vector<uint8_t> pack = {0xc2, static_cast<uint8_t>(records.size())};
  for (const auto& record : records) {
    const size_t n = record.size() < 3 ? 0 : record.size() - 3;
    pack.push_back(0);
    pack.push_back(static_cast<uint8_t>(n));
    pack.push_back(static_cast<uint8_t>(n >> 8));
    pack.insert(pack.end(), record.begin(), record.end());
  }
  return pack;
}

inline std::vector<uint8_t> singlePack(const std::vector<uint8_t>& record) {
  return makePack({record});
}
} // namespace fixture_pack
