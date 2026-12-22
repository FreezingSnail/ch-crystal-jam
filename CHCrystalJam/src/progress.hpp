#pragma once
#include <stdint.h>
#include "levels_data.hpp"

namespace progress {

constexpr uint8_t SLOT_COUNT = levels::builtin::PACK_LEVEL_COUNT;
constexpr uint8_t CAPACITY = 250;
static_assert(levels::builtin::PACK_LEVEL_COUNT <= CAPACITY, "Too many campaign slots");
constexpr uint8_t SELECTOR = 0xFF;
constexpr uint8_t SAVE_VERSION = 3;

struct Data {
    uint8_t completed[(CAPACITY + 7) / 8];
};
static_assert(sizeof(Data) == 32, "CRJM v3 stores one completion bit per slot");

struct LegacyData { uint8_t completed[16]; };

inline void migrate(Data& d, const LegacyData& old) {
    d = {};
    for (unsigned i = 0; i < sizeof old.completed; ++i) d.completed[i] = old.completed[i];
}

// save::load validates the magic, version and CRC. Keep inactive bits intact.
inline void boot(Data& d, bool loaded) {
    if (!loaded) d = {};
}

inline bool solved(const Data& d, uint16_t slot) {
    return slot < CAPACITY && (d.completed[slot / 8] & (1u << (slot % 8))) != 0;
}

// True means the caller has a new completion to persist.
inline bool recordWin(Data& d, uint16_t slot, uint16_t slotCount = SLOT_COUNT) {
    if (slotCount > CAPACITY || slot >= slotCount || solved(d, slot)) return false;
    d.completed[slot / 8] |= static_cast<uint8_t>(1u << (slot % 8));
    return true;
}

// SELECTOR starts at slot zero on boot. Otherwise advance past the current slot.
inline uint8_t nextUnsolved(const Data& d, uint16_t fromSlot = SELECTOR,
                            uint16_t slotCount = SLOT_COUNT) {
    if (slotCount == 0 || slotCount > CAPACITY ||
        (fromSlot != SELECTOR && fromSlot >= slotCount)) return SELECTOR;
    uint16_t slot = fromSlot == SELECTOR ? 0 : fromSlot + 1;
    for (uint16_t n = 0; n < slotCount; ++n) {
        if (slot == slotCount) slot = 0;
        if (!solved(d, slot)) return static_cast<uint8_t>(slot);
        ++slot;
    }
    return SELECTOR;
}

} // namespace progress
