#pragma once
// Pure host-testable UI and campaign state machine: no Arduino or CHGame.
// Screens: PLAY, PAUSE, SELECTOR. Saves are completion bits only; flash I/O
// stays in the sketch (savePending is the yxu.8 hook).

#include <stdint.h>
#include <algorithm>

#include "game.hpp"
#include "levels.hpp"
#include "progress.hpp"

namespace ui {

enum Group : uint8_t { GROUP_STORY, GROUP_MEDIUM, GROUP_EXPERT, GROUP_SUPER, GROUP_COUNT };
constexpr uint8_t MENU_MUSIC = GROUP_COUNT;
constexpr uint8_t MENU_SHUFFLE = MENU_MUSIC + 1;
constexpr uint8_t MENU_COUNT = GROUP_COUNT + 2;

// Difficulty is a property of the permanent campaign slots. The browser's
// Story/Bonus presentation order can change without moving saves or tiers.
constexpr uint8_t starts[] = {0, 8, 26, 49, progress::SLOT_COUNT};
static_assert(progress::SLOT_COUNT > 49, "Campaign needs all four tiers");

enum Screen : uint8_t { PLAY = 0, PAUSE = 1, SELECTOR = 2, SPLASH = 3, MENU = 4 };

enum Action : uint8_t {
    ACT_NONE = 0,
    ACT_RESUME,
    ACT_RESTART,
    ACT_LEVEL_SELECT,
    ACT_LAUNCH,
    ACT_NEXT,
    ACT_COMPLETE,
    ACT_CANCEL
};

struct State {
    uint8_t screen;
    uint8_t currentSlot;   // 0..active-1 physical slot of current attempt
    uint8_t group;         // difficulty group
    uint8_t selectedSlot;  // physical slot under selector cursor
    uint8_t pauseIndex;    // 0 Resume, 1 Restart, 2 Level Select
    bool winHandled;
    bool savePending;      // yxu.8 flashes this after a first completion
    bool unsaved;
    bool canResume;
    uint8_t menuChoice;
};

inline uint8_t groupOfSlot(uint16_t slot) {
    return slot < starts[1] ? GROUP_STORY : slot < starts[2] ? GROUP_MEDIUM :
           slot < starts[3] ? GROUP_EXPERT : GROUP_SUPER;
}

inline uint8_t groupCount(uint8_t group) {
    return group < GROUP_COUNT ? starts[group+1] - starts[group] : 0;
}

inline uint8_t groupSlot(uint8_t group, uint16_t index) {
    return index < groupCount(group) ? starts[group] + index : 0xff;
}

inline uint8_t groupIndexOfSlot(uint16_t slot) {
    return slot < levels::slotCount() ? slot - starts[groupOfSlot(slot)] : 0xff;
}

inline const char* groupTitle(uint8_t group) {
    static const char* const titles[] = {"TUTORIAL", "MEDIUM", "EXPERT", "SUPER EX", "MUSIC", "SHUFFLE"};
    return titles[group];
}

inline const char* profileShort(uint16_t slot) {
    static const char* const labels[] = {"L", "M", "EX", "SX"};
    return labels[groupOfSlot(slot)];
}

inline uint8_t profileNumber(uint16_t slot) {
    return groupIndexOfSlot(slot) + 1;
}

inline bool collectionComplete(const progress::Data& prog, uint8_t group) {
    const uint8_t count = groupCount(group);
    if (count == 0) return false;
    for (uint8_t i = 0; i < count; ++i) {
        const uint8_t slot = groupSlot(group, i);
        if (slot == 0xFF || !progress::solved(prog, slot)) return false;
    }
    return true;
}

inline bool allComplete(const progress::Data& prog) {
    const uint16_t count = levels::slotCount();
    if (count == 0) return false;
    for (uint16_t slot = 0; slot < count; ++slot) {
        if (!progress::solved(prog, slot)) return false;
    }
    return true;
}

// Next unsolved physical slot after fromSlot within one collection's
// presentation order, wrapping inside that collection only.
inline uint8_t nextUnsolvedInCollection(const progress::Data& prog,
                                        uint8_t group,
                                        uint16_t fromSlot) {
    const uint8_t count = groupCount(group);
    if (count == 0) return 0xFF;
    int start = -1;
    for (uint8_t i = 0; i < count; ++i) {
        if (groupSlot(group, i) == fromSlot) {
            start = static_cast<int>(i);
            break;
        }
    }
    for (uint8_t n = 1; n <= count; ++n) {
        int idx = (start + static_cast<int>(n)) % static_cast<int>(count);
        if (idx < 0) idx += count;
        const uint8_t slot = groupSlot(group, static_cast<uint16_t>(idx));
        if (slot != 0xFF && !progress::solved(prog, slot)) return slot;
    }
    return 0xFF;
}

inline void openSelector(State& ui) {
    ui.group = groupOfSlot(ui.currentSlot);
    ui.selectedSlot = ui.currentSlot;
    ui.screen = SELECTOR;
}

// StartSlot SELECTOR (all complete boot later) loads slot 0 and opens the
// selector. The caller has already booted progress::Data.
inline void init(State& ui, game::State& st, progress::Data& prog,
                 uint8_t startSlot) {
    (void)prog;
    ui.pauseIndex = 0;
    ui.winHandled = false;
    ui.savePending = false;
    ui.unsaved = false;
    ui.canResume = false;
    ui.menuChoice = 0;
    if (startSlot == progress::SELECTOR) {
        game::loadBuiltin(st, 0);
        ui.currentSlot = 0;
        openSelector(ui);
        return;
    }
    uint8_t slot = startSlot < levels::slotCount() ? startSlot : 0;
    if (!game::loadBuiltin(st, slot) && slot != 0) {
        slot = 0;
        game::loadBuiltin(st, 0);
    }
    ui.currentSlot = slot;
    ui.screen = PLAY;
}

inline void startSplash(State &u) {
    u.screen = SPLASH;
}
inline void enterMenu(State &u, const progress::Data &p) {
    u.screen = MENU;
    const uint8_t next = progress::nextUnsolved(p);
    u.menuChoice = next == progress::SELECTOR ? GROUP_STORY : groupOfSlot(next);
}
inline bool finishSplash(State &u, const progress::Data &p, bool buttonPressed) {
    if (u.screen != SPLASH || !buttonPressed)
        return false;
    enterMenu(u, p);
    return true;
}
inline void cancelMenu(State &u) {
    if (u.screen == MENU && u.canResume)
        u.screen = PLAY;
}
inline uint8_t firstSlot(uint8_t group, const progress::Data &p) {
    const uint8_t count = groupCount(group);
    if (!count)
        return 0xFF;
    for (uint8_t i = 0; i < count; ++i) {
        const uint8_t slot = groupSlot(group, i);
        if (slot != 0xFF && !progress::solved(p, slot))
            return slot;
    }
    return groupSlot(group, 0);
}
inline void moveMenu(State &u, int d) {
    if (u.screen == MENU)
        u.menuChoice = (u.menuChoice + MENU_COUNT + d) % MENU_COUNT;
}
inline bool openMenuChoice(State &u, const progress::Data &p) {
    if (u.screen != MENU)
        return false;
    const uint8_t slot = firstSlot(u.menuChoice, p);
    if (slot == 0xFF)
        return false;
    u.group = u.menuChoice;
    u.selectedSlot = slot;
    u.screen = SELECTOR;
    return true;
}

inline void confirmMenu(State &u, const progress::Data &p, bool &muted,
                        bool &shuffle) {
    if (u.screen != MENU) return;
    if (u.menuChoice == MENU_MUSIC)
        muted = !muted;
    else if (u.menuChoice == MENU_SHUFFLE)
        shuffle = !shuffle;
    else
        openMenuChoice(u, p);
}

// --- Pause ---------------------------------------------------------------

inline bool openPause(State& ui) {
    if (ui.screen != PLAY) return false;
    ui.pauseIndex = 0;
    ui.screen = PAUSE;
    return true;
}

inline void movePause(State& ui, int delta) {
    if (ui.screen != PAUSE) return;
    int idx = (static_cast<int>(ui.pauseIndex) + delta) % 3;
    if (idx < 0) idx += 3;
    ui.pauseIndex = static_cast<uint8_t>(idx);
}

// Restart resets the attempt only: progress and savePending stay untouched.
inline Action confirmPause(State& ui, game::State& st) {
    if (ui.screen != PAUSE) return ACT_NONE;
    if (ui.pauseIndex == 1) {
        if (!game::restart(st)) game::loadBuiltin(st, ui.currentSlot);
        ui.winHandled = false;
        ui.screen = PLAY;
        return ACT_RESTART;
    }
    if (ui.pauseIndex == 2) {
        ui.canResume = true;
        ui.screen = MENU;
        ui.menuChoice = groupOfSlot(ui.currentSlot);
        return ACT_LEVEL_SELECT;
    }
    ui.screen = PLAY;
    return ACT_RESUME;
}

inline Action cancelPause(State& ui) {
    if (ui.screen != PAUSE) return ACT_NONE;
    ui.screen = PLAY;
    return ACT_CANCEL;
}

// --- Selector ------------------------------------------------------------

inline void moveGroup(State& ui, int delta) {
    if (ui.screen != SELECTOR) return;
    int g = (static_cast<int>(ui.group) + delta) % GROUP_COUNT;
    if (g < 0) g += GROUP_COUNT;
    const uint8_t newGroup = static_cast<uint8_t>(g);
    int offset = static_cast<int>(groupIndexOfSlot(ui.selectedSlot));
    const int count = static_cast<int>(groupCount(newGroup));
    if (count <= 0) return;
    if (offset < 0) offset = 0;
    if (offset >= count) offset = count - 1;
    const uint8_t slot = groupSlot(newGroup, static_cast<uint16_t>(offset));
    if (slot == 0xFF) return;
    ui.group = newGroup;
    ui.selectedSlot = slot;
}

inline uint8_t selectorFirstRow(uint8_t index, uint8_t cols) {
    return (index / cols / 6) * 6;
}

inline void moveGrid(State &ui, int dx, int dy) {
    if (ui.screen != SELECTOR)
        return;
    const int count = groupCount(ui.group);
    if (count <= 0)
        return;
    const int cols = count <= 12 ? 4 : 6;
    int index = groupIndexOfSlot(ui.selectedSlot);
    if (index < 0 || index >= count)
        index = 0;
    const int row = index / cols;
    const int col = index % cols;
    if (dx != 0) {
        const int rowStart = row * cols;
        const int rowCount = std::min(cols, count - rowStart);
        int nextCol = (col + dx) % rowCount;
        if (nextCol < 0)
            nextCol += rowCount;
        index = rowStart + nextCol;
    } else if (dy != 0) {
        const int rows = (count + cols - 1) / cols;
        int nextRow = (row + dy) % rows;
        if (nextRow < 0)
            nextRow += rows;
        index = nextRow * cols + col;
        if (index >= count)
            index = count - 1;
    }
    const uint8_t slot = groupSlot(ui.group, static_cast<uint16_t>(index));
    if (slot != 0xFF)
        ui.selectedSlot = slot;
}

inline bool launchSelected(State &ui, game::State &st) {
    if (ui.screen != SELECTOR)
        return false;
    const uint8_t slot = ui.selectedSlot;
    if (slot >= levels::slotCount())
        return false;
    if (!game::loadBuiltin(st, slot))
        return false;
    ui.currentSlot = slot;
    ui.winHandled = false;
    ui.pauseIndex = 0;
    ui.canResume = true;
    ui.screen = PLAY;
    return true;
}

// Cancel returns to the menu; the attempted board and current slot stay intact.
inline Action cancelSelector(State &ui) {
    if (ui.screen != SELECTOR)
        return ACT_NONE;
    ui.screen = MENU;
    ui.menuChoice = ui.group;
    return ACT_CANCEL;
}

// --- Win flow ------------------------------------------------------------

inline void syncWin(State &ui, const game::State &st, progress::Data &prog) {
    if (!st.won) {
        ui.winHandled = false;
        return;
    }
    if (ui.winHandled)
        return;
    if (progress::recordWin(prog, ui.currentSlot, levels::slotCount())) {
        ui.savePending = true;
    }
    ui.winHandled = true;
}

inline Action advanceWin(State &ui, game::State &st, progress::Data &prog) {
    if (ui.screen != PLAY || !st.won) return ACT_NONE;
    syncWin(ui, st, prog);
    const uint8_t group = groupOfSlot(ui.currentSlot);
    const uint8_t next =
        nextUnsolvedInCollection(prog, group, ui.currentSlot);
    if (next != 0xFF) {
        if (!game::loadBuiltin(st, next)) return ACT_NONE;
        ui.currentSlot = next;
        ui.winHandled = false;
        ui.screen = PLAY;
        return ACT_NEXT;
    }
    // Offer the next unfinished tier without starting a board automatically.
    for (uint8_t g = group + 1; g < GROUP_COUNT; ++g) {
        if (collectionComplete(prog, g)) continue;
        ui.canResume = true;
        ui.screen = MENU;
        ui.menuChoice = g;
        openMenuChoice(ui, prog);
        return ACT_LEVEL_SELECT;
    }
    openSelector(ui);
    return allComplete(prog) ? ACT_COMPLETE : ACT_LEVEL_SELECT;
}

// Short two-line lesson prompts for slots 0..7 (<= 31 chars per line).
// Null for other slots. String literals live in program flash.
inline const char* lessonPrompt(uint16_t slot) {
    switch (slot) {
        case 0:
            return "AIM WITH ARROWS. PRESS A\nTO DRILL DIRT AND GEMS.";
        case 1:
            return "LINKED SAPPHIRES CLEAR\nTOGETHER EDGE TO EDGE.";
        case 2:
            return "RUBY CLEARS A 3X3 BLAST.\nCATCH THE TRAIL UPWARD.";
        case 3:
            return "EMERALD BEAMS FOLLOW\nYOUR STRIKE DIRECTION.";
        case 4:
            return "AMETHYST TURNS A BEAM\nCLOCKWISE ONCE.";
        case 5:
            return "SAPPHIRE SEAMS PASS THE\nPULSE TO NEARBY GEMS.";
        case 6:
            return "RUBY BLASTS TRIGGER OTHER\nCRYSTALS IN THE PULSE.";
        case 7:
            return "COLLECT THE RELAY, TURN\nAT AMETHYST, REACH EXIT.";
        default:
            return nullptr;
    }
}

}  // namespace ui
