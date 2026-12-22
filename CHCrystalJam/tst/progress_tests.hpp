#pragma once
#include <cstdio>
#include <cstring>
#include "../src/progress.hpp"

namespace progress_tests {
inline int run() {
    using namespace progress;
    int fails = 0;
    auto check = [&fails](bool cond, const char* what) {
        if (!cond) {
            std::printf("FAIL %s\n", what);
            ++fails;
        }
    };
    Data d;
    std::memset(&d, 0xff, sizeof d);
    boot(d, false);
    const Data blank{};
    check(std::memcmp(&d, &blank, sizeof d) == 0, "missing or incompatible save starts empty");
    check(nextUnsolved(d) == 0, "boot selects first unsolved");
    check(recordWin(d, 0) && recordWin(d, 7) && recordWin(d, 8) &&
          recordWin(d, 41) && recordWin(d, 127, CAPACITY), "first wins request saves");
    const Data expected{{0x81, 1, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x80}};
    check(std::memcmp(&d, &expected, sizeof d) == 0, "stable LSB-first bytes");
    boot(d, true);
    check(nextUnsolved(d) == 1 && nextUnsolved(d, 249) == 1, "boot and wrap skip solved");
    check(!recordWin(d, 7) && !recordWin(d, 250) && !recordWin(d, 128, 128) &&
          !recordWin(d, 1, 251) && !recordWin(d, 256) && !solved(d, 128),
          "repeats and invalid slots never request writes");
    check(std::memcmp(&d, &expected, sizeof d) == 0, "no collateral changes");
    check(nextUnsolved(d, 250) == SELECTOR && nextUnsolved(d, 0, 0) == SELECTOR &&
          nextUnsolved(d, 0, 251) == SELECTOR, "reject invalid cursor or count");
    d = {};
    for (uint16_t i = 0; i < CAPACITY; ++i) {
        check(nextUnsolved(d, SELECTOR, CAPACITY) == i, "first unsolved in full catalog");
        check(recordWin(d, i, CAPACITY) && solved(d, i), "set each bit");
        check(!recordWin(d, i, CAPACITY), "replay never requests a save");
        if (i == SLOT_COUNT - 1) check(nextUnsolved(d) == SELECTOR, "ignore future slots");
    }
    check(nextUnsolved(d, 127, CAPACITY) == SELECTOR, "all 250 complete");

    // CRJM v3 stable physical-slot bits for added high slots and active count.
    {
        Data high{};
        check(recordWin(high, 42, 44) && recordWin(high, 43, 44) &&
                  recordWin(high, 127, 128),
              "record high physical slots");
        check(solved(high, 42) && solved(high, 43) && solved(high, 127),
              "high slot bits reported solved");
        check(!solved(high, 44) && !solved(high, 126),
              "unrelated high bits untouched");
        const Data expectedHigh{
            {0, 0, 0, 0, 0, 0x0C, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x80}};
        check(sizeof(high) == 32 &&
                  std::memcmp(&high, &expectedHigh, sizeof high) == 0,
              "CRJM v3 byte layout for slots 42, 43, 127");
        check(!recordWin(high, 44, 44) && !solved(high, 44),
              "active count 44 rejects slot 44");
        Data reordered{};
        check(recordWin(reordered, 43, 44) && recordWin(reordered, 42, 44) &&
                  recordWin(reordered, 127, 128),
              "record high slots in different display order");
        check(std::memcmp(&reordered, &expectedHigh, sizeof high) == 0,
              "completion bits depend only on physical slot, not order");
    }
    LegacyData old{{1}};
    old.completed[15] = 128;
    migrate(d, old);
    check(solved(d, 0) && solved(d, 127) && !solved(d, 128) && !solved(d, 249), "v2 migration");
    check(recordWin(d,249,250) && solved(d,249) && !recordWin(d,250,250), "last slot");
    return fails;
}
} // namespace progress_tests
