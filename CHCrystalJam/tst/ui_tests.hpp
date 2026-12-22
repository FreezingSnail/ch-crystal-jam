#pragma once
// Host tests for the pure UI/campaign state machine in src/ui.hpp.

#include <cstdio>
#include <cstring>

#include "../src/ui.hpp"

namespace ui_tests {


inline bool sameAttempt(const game::State& a, const game::State& b) {
    if (a.slot != b.slot || a.cells != b.cells || a.width != b.width ||
        a.height != b.height || a.pos != b.pos || a.aim != b.aim ||
        a.energy != b.energy || a.energyMax != b.energyMax ||
        a.cutCount != b.cutCount || a.gemsLeft != b.gemsLeft ||
        a.won != b.won || a.msg != b.msg || a.msgArg != b.msgArg ||
        a.previewCount != b.previewCount) {
        return false;
    }
    for (uint16_t i = 0; i < a.cells; ++i) {
        if (a.board[i] != b.board[i]) return false;
    }
    return true;
}

inline int run() {
    int fails = 0;
    auto check = [&fails](bool cond, const char* what) {
        if (!cond) {
            std::printf("FAIL %s\n", what);
            ++fails;
        }
    };

    const uint8_t bounds[] = {0,8,26,49,250};
    const char* titles[] = {"TUTORIAL","MEDIUM","EXPERT","SUPER EX"};
    const char* shorts[] = {"L","M","EX","SX"};
    check(ui::GROUP_COUNT == 4 && ui::MENU_COUNT == 6, "four tiers plus music and shuffle");
    progress::Data completed{};
    for (uint8_t g = 0; g < ui::GROUP_COUNT; ++g) {
        const int count = bounds[g+1] - bounds[g];
        check(ui::groupCount(g) == count && ui::groupSlot(g, count) == 0xff, "tier extent");
        check(std::strcmp(ui::groupTitle(g), titles[g]) == 0, "tier label");
        ui::State menu{};
        ui::enterMenu(menu, completed);
        check(menu.menuChoice == g && ui::openMenuChoice(menu, completed) &&
              menu.selectedSlot == bounds[g], "boot focuses first incomplete tier");
        for (int i = 0; i < count; ++i) {
            const int slot = bounds[g] + i;
            check(ui::groupOfSlot(slot) == g && ui::groupIndexOfSlot(slot) == i &&
                  ui::groupSlot(g,i) == slot, "tier slot round trip");
            check(std::strcmp(ui::profileShort(slot), shorts[g]) == 0 &&
                  ui::profileNumber(slot) == i+1, "HUD matches selector");
            progress::recordWin(completed,slot);
        }
        check(ui::collectionComplete(completed,g), "tier complete");
        if (g+1 < ui::GROUP_COUNT) {
            ui::State u{};
            game::State st{};
            ui::init(u,st,completed,bounds[g+1]-1);
            st.won = true;
            check(ui::advanceWin(u,st,completed) == ui::ACT_LEVEL_SELECT &&
                  u.group == g+1 && u.selectedSlot == bounds[g+1], "advance to next tier selector");
        }
    }
    check(ui::groupSlot(ui::MENU_MUSIC,0) == 0xff, "music has no levels");

    // Init: normal slot, 0, and out of range.
    {
        ui::State menu{};
        menu.screen = ui::MENU;
        menu.menuChoice = ui::GROUP_SUPER;
        ui::moveMenu(menu, 1);
        check(menu.menuChoice == ui::MENU_MUSIC, "menu navigation reaches music option");
        bool muted = false;
        bool shuffle = true;
        progress::Data progress{};
        ui::confirmMenu(menu, progress, muted, shuffle);
        check(muted && menu.screen == ui::MENU, "music off stays in the menu");
        ui::confirmMenu(menu, progress, muted, shuffle);
        check(!muted && menu.screen == ui::MENU, "music on stays in the menu");
        ui::moveMenu(menu, 1);
        check(menu.menuChoice == ui::MENU_SHUFFLE,
              "shuffle setting follows music in the menu");
        ui::confirmMenu(menu, progress, muted, shuffle);
        check(!shuffle && menu.screen == ui::MENU,
              "shuffle off stays in the menu");
        ui::confirmMenu(menu, progress, muted, shuffle);
        check(shuffle && menu.screen == ui::MENU,
              "shuffle on stays in the menu");
        ui::moveMenu(menu, 1);
        check(menu.menuChoice == ui::GROUP_STORY,
              "menu navigation wraps from shuffle to tutorial");
    }
    {
        progress::Data prog{};
        game::State st;
        ui::State u;
        ui::init(u, st, prog, 0);
        ui::startSplash(u);
        check(u.screen == ui::SPLASH, "splash activation after init");
        for (int i = 0; i < 600; ++i)
            ui::finishSplash(u, prog, false);
        check(u.screen == ui::SPLASH, "splash waits indefinitely for input");
        check(ui::finishSplash(u, prog, true) && u.screen == ui::MENU,
              "button press opens menu after idle");
        check(!ui::finishSplash(u, prog, true), "splash input only applies on splash");
        ui::State noResume{};
        noResume.screen = ui::MENU;
        noResume.canResume = false;
        ui::cancelMenu(noResume);
        check(noResume.screen == ui::MENU,
              "menu cancel stays when no attempt can resume");
        check(ui::firstSlot(ui::GROUP_STORY, prog) == 0,
              "empty progress focuses first tutorial");
        progress::recordWin(prog, 0);
        check(ui::firstSlot(ui::GROUP_STORY, prog) == 1,
              "saved tutorial focus advances to first unsolved");
        for (uint16_t s = 1; s < 8; ++s) progress::recordWin(prog, s);
        ui::enterMenu(u, prog);
        check(u.menuChoice == ui::GROUP_MEDIUM &&
                  ui::firstSlot(ui::GROUP_MEDIUM, prog) == 8,
              "completed tutorials boot to Medium first unsolved");
        for (uint16_t s = 8; s < progress::SLOT_COUNT; ++s) progress::recordWin(prog, s);
        check(ui::firstSlot(ui::GROUP_MEDIUM, prog) == 8,
              "completed group replay selects its first slot");
    }

    {
        progress::Data prog{};
        progress::boot(prog, false);
        game::State st;
        ui::State u;
        ui::init(u, st, prog, 5);
        check(u.screen == ui::PLAY && u.currentSlot == 5 &&
                  st.slot == 5 && u.pauseIndex == 0 &&
                  !u.winHandled && !u.savePending && !u.unsaved &&
                  st.pack != nullptr,
              "init loads start slot into PLAY");
        ui::init(u, st, prog, 0);
        u.canResume = true;
        check(u.currentSlot == 0 && st.slot == 0 &&
                  u.screen == ui::PLAY && u.pauseIndex == 0,
              "init resets ui fields");
        ui::init(u, st, prog, 249);
        check(u.currentSlot == 249 && st.slot == 249,
              "init accepts last active slot");
        ui::init(u, st, prog, 250);
        check(u.currentSlot == 0 && st.slot == 0 &&
                  u.screen == ui::PLAY,
              "init clamps inactive start slot to zero");
    }

    // Init: SELECTOR (all-complete boot) loads slot 0 and opens selector.
    {
        progress::Data prog{};
        for (uint16_t s = 0; s < progress::SLOT_COUNT; ++s) {
            progress::recordWin(prog, s);
        }
        game::State st;
        ui::State u;
        ui::init(u, st, prog, progress::SELECTOR);
        check(ui::allComplete(prog), "all 250 complete helper");
        check(ui::collectionComplete(prog, ui::GROUP_STORY) &&
                  ui::collectionComplete(prog, ui::GROUP_MEDIUM),
              "all complete implies both collections complete");
        check(u.screen == ui::SELECTOR && u.currentSlot == 0 &&
                  u.group == ui::GROUP_STORY && u.selectedSlot == 0 &&
                  st.slot == 0,
              "selector init loads slot 0 with selector open");
    }

    // Completion split boundaries.
    {
        progress::Data prog{};
        check(!ui::allComplete(prog), "empty progress not complete");
        check(!ui::collectionComplete(prog, ui::GROUP_STORY) &&
                  !ui::collectionComplete(prog, ui::GROUP_SUPER),
              "empty collections not complete");
        for (uint16_t s = 0; s < 8; ++s) progress::recordWin(prog, s);
        check(ui::collectionComplete(prog, ui::GROUP_STORY),
              "story collection complete");
        check(!ui::collectionComplete(prog, ui::GROUP_SUPER),
              "medium collection independent");
        check(!ui::allComplete(prog), "story complete alone not campaign");
        for (uint16_t s = 8; s < progress::SLOT_COUNT - 1; ++s) {
            progress::recordWin(prog, s);
        }
        check(!ui::collectionComplete(prog, ui::GROUP_SUPER) &&
                  !ui::allComplete(prog),
              "249 of 250 not complete");
        progress::recordWin(prog, progress::SLOT_COUNT - 1);
        check(ui::collectionComplete(prog, ui::GROUP_SUPER),
              "Super Expert complete at 250");
        check(ui::allComplete(prog), "250 of 250 complete");
        // Inactive high slots do not affect campaign completion.
        progress::Data high{};
        for (uint16_t s = 0; s < progress::SLOT_COUNT; ++s) {
            progress::recordWin(high, s);
        }
        high.completed[31] |= 0xfc;
        check(ui::allComplete(high),
              "inactive slots beyond active count ignored");
    }

    // Selector reachability, presentation wrap, deterministic moves.
    {
        progress::Data prog{};
        game::State st;
        ui::State u;
        ui::init(u, st, prog, 0);
        ui::openSelector(u);
        check(u.screen == ui::SELECTOR && u.group == ui::GROUP_STORY &&
                  u.selectedSlot == 0,
              "open selector from PLAY selects current collection");
        bool seen[progress::SLOT_COUNT] = {};
        for (uint8_t g = 0; g < ui::GROUP_COUNT; ++g) {
            check(u.group == g, "selector collection order");
            const uint8_t count = ui::groupCount(g);
            const uint8_t first = u.selectedSlot;
            const int cols = count <= 12 ? 4 : 6;
            const int rows = (count + cols - 1) / cols;
            for (int row = 0; row < rows; ++row) {
                const int width = std::min(cols, static_cast<int>(count) - row * cols);
                for (int col = 0; col < width; ++col) {
                    const uint8_t index = static_cast<uint8_t>(row * cols + col);
                    check(ui::groupOfSlot(u.selectedSlot) == g,
                          "visited slot belongs to current collection");
                    check(u.selectedSlot == ui::groupSlot(g, index),
                          "grid visits presentation order");
                    seen[u.selectedSlot] = true;
                    ui::moveGrid(u, 1, 0);
                }
                ui::moveGrid(u, 0, 1);
            }
            check(u.selectedSlot == first, "grid wraps within collection");
            ui::moveGroup(u, 1);
        }
        check(u.group == ui::GROUP_STORY, "moveGroup wraps back to story");
        for (uint16_t s = 0; s < progress::SLOT_COUNT; ++s) {
            check(seen[s], "all 250 slots reachable by navigation");
        }
        ui::moveGroup(u, -1);
        check(u.group == ui::GROUP_SUPER &&
                  ui::groupOfSlot(u.selectedSlot) == ui::GROUP_SUPER,
              "moveGroup negative wraps to Super Expert");
        ui::moveGroup(u, 1);
        check(u.group == ui::GROUP_STORY, "moveGroup positive wraps to story");

        // Determinism: same cursor path gives same slots.
        ui::State a = u;
        ui::State b = u;
        for (int i = 0; i < 9; ++i) {
            ui::moveGroup(a, 1);
            ui::moveGroup(b, 1);
            ui::moveGrid(a, i % 3, 0);
            ui::moveGrid(b, i % 3, 0);
            check(a.selectedSlot == b.selectedSlot && a.group == b.group,
                  "collection moves deterministic");
        }

        // Edge wraps at collection boundaries.
        ui::State w;
        ui::init(w, st, prog, 0);
        ui::openSelector(w);
        ui::moveGrid(w, -1, 0);
        check(w.selectedSlot == 3, "story row wraps backward to last cell");
        ui::moveGrid(w, 1, 0);
        check(w.selectedSlot == 0, "story wraps forward to slot 0");
        ui::moveGroup(w, 1);
        check(w.group == ui::GROUP_MEDIUM && w.selectedSlot == 8,
              "group story->medium preserves offset");
        ui::moveGrid(w, -1, 0);
        check(ui::groupIndexOfSlot(w.selectedSlot) == 5, "medium first row wraps backward");
        ui::moveGrid(w, 1, 0);
        check(w.selectedSlot == 8, "medium wraps forward to slot 8");
        ui::moveGroup(w, -1);
        check(w.group == ui::GROUP_STORY && w.selectedSlot == 0,
              "group medium->story preserves offset");
        // Offset preserved across a toggle and clamped when too large.
        ui::State c;
        ui::init(c, st, prog, 5);
        ui::openSelector(c);
        ui::moveGroup(c, 1);
        check(c.group == ui::GROUP_MEDIUM && c.selectedSlot == 13,
              "toggle preserves collection index 5");
        ui::moveGroup(c, -1);
        check(c.group == ui::GROUP_STORY && c.selectedSlot == 5,
              "toggle back restores same index");
        ui::State clamp;
        ui::init(clamp, st, prog, 249);
        ui::openSelector(clamp);
        check(clamp.group == ui::GROUP_SUPER, "open selector at Super Expert slot");
        ui::moveGroup(clamp, 1);
        check(clamp.group == ui::GROUP_STORY && clamp.selectedSlot == 7,
              "toggle clamps oversized medium index into story");
        ui::moveGroup(clamp, 1);
        check(clamp.group == ui::GROUP_MEDIUM && clamp.selectedSlot == 15,
              "toggle back uses clamped index");
    }

    // Pause open/move/cancel/resume.
    {
        progress::Data prog{};
        game::State st;
        ui::State u;
        ui::init(u, st, prog, 0);
        ui::movePause(u, 1);
        check(u.screen == ui::PLAY && u.pauseIndex == 0,
              "pause move ignored outside pause");
        check(ui::openPause(u), "open pause from PLAY");
        check(u.screen == ui::PAUSE && u.pauseIndex == 0,
              "pause starts at Resume");
        check(!ui::openPause(u), "open pause ignored outside PLAY");
        ui::movePause(u, 1);
        check(u.pauseIndex == 1, "pause down");
        ui::movePause(u, 1);
        check(u.pauseIndex == 2, "pause down again");
        ui::movePause(u, 1);
        check(u.pauseIndex == 0, "pause wraps forward");
        ui::movePause(u, -1);
        check(u.pauseIndex == 2, "pause wraps backward");
        ui::movePause(u, -2);
        check(u.pauseIndex == 0, "pause wraps multi step");
        check(ui::confirmPause(u, st) == ui::ACT_RESUME &&
                  u.screen == ui::PLAY,
              "pause confirm resume");
        check(ui::openPause(u), "reopen pause");
        ui::movePause(u, 1);
        check(ui::cancelPause(u) == ui::ACT_CANCEL &&
                  u.screen == ui::PLAY,
              "pause cancel returns PLAY");
        check(u.pauseIndex == 1, "pause cancel leaves index");
        check(ui::cancelPause(u) == ui::ACT_NONE,
              "cancel ignored outside pause");
        check(ui::confirmPause(u, st) == ui::ACT_NONE,
              "confirm ignored outside pause");
    }

    // Restart resets attempt, winHandled, keeps progress and savePending.
    {
        progress::Data prog{};
        game::State st;
        ui::State u;
        ui::init(u, st, prog, 0);
        game::pressA(st);
        game::refreshPreview(st);
        check(st.cutCount == 1 && st.energy == 4,
              "attempt mutated before restart");
        progress::recordWin(prog, 12);
        ui::openPause(u);
        ui::movePause(u, 1);
        u.savePending = true;
        u.unsaved = true;
        u.winHandled = true;
        check(ui::confirmPause(u, st) == ui::ACT_RESTART,
              "confirm restart action");
        check(u.screen == ui::PLAY && u.pauseIndex == 1,
              "restart returns PLAY keeping pause index");
        check(st.cutCount == 0 && st.energy == 5 && st.pos == 37 &&
                  !st.won,
              "restart resets game attempt");
        check(!u.winHandled, "restart resets winHandled");
        check(u.savePending && u.unsaved,
              "restart preserves savePending and unsaved");
        check(progress::solved(prog, 12),
              "restart preserves progress");
    }

    // Level Select/cancel leaves the attempt and current slot untouched.
    {
        progress::Data prog{};
        game::State st;
        ui::State u;
        ui::init(u, st, prog, 0);
        game::pressA(st);
        game::refreshPreview(st);
        game::State before = st;
        ui::openPause(u);
        ui::movePause(u, 2);
        check(ui::confirmPause(u, st) == ui::ACT_LEVEL_SELECT,
              "confirm level select action");
        check(u.screen == ui::MENU && u.currentSlot == 0,
              "level select opens menu from current slot");
        check(sameAttempt(st, before),
              "level select leaves attempt untouched");
        ui::cancelMenu(u);
        check(u.screen == ui::PLAY && u.currentSlot == 0,
              "menu cancel returns PLAY to resumable attempt");
        check(sameAttempt(st, before),
              "selector cancel leaves attempt untouched");

        ui::State m;
        game::State ms;
        ui::init(m, ms, prog, 20);
        m.canResume = true;
        game::pressA(ms);
        game::State mbefore = ms;
        ui::openPause(m);
        ui::movePause(m, 2);
        check(ui::confirmPause(m, ms) == ui::ACT_LEVEL_SELECT &&
                  m.screen == ui::MENU,
              "pause level select opens menu");
        check(m.menuChoice == ui::GROUP_MEDIUM,
              "pause level select defaults to Medium");
        ui::openMenuChoice(m, prog);
        check(m.group==ui::GROUP_MEDIUM && m.selectedSlot==8,
              "menu opens first unsolved medium slot");
        check(ui::cancelSelector(m) == ui::ACT_CANCEL &&
                  m.currentSlot == 20 && m.screen == ui::MENU,
              "cancel selector returns to menu");
        ui::cancelMenu(m);
        check(m.screen == ui::PLAY, "menu cancel resumes saved attempt");
        check(sameAttempt(ms, mbefore),
              "cancel selector preserves medium attempt");
    }

    // Launch loads selected physical slot and preserves savePending/unsaved.
    {
        progress::Data prog{};
        game::State st;
        ui::State u;
        ui::init(u, st, prog, 0);
        ui::openSelector(u);
        ui::moveGroup(u, 1);
        ui::moveGrid(u, 2, 0);
        check(u.group == ui::GROUP_MEDIUM && u.selectedSlot == 10,
              "selector moved to slot 10");
        u.winHandled = true;
        u.savePending = true;
        u.unsaved = true;
        game::State fresh;
        game::loadBuiltin(fresh, 10);
        check(ui::launchSelected(u, st), "launch selected succeeds");
        check(u.screen == ui::PLAY && u.currentSlot == 10 &&
                  st.slot == 10 && !u.winHandled,
              "launch sets current slot and clears winHandled");
        check(u.savePending && u.unsaved,
              "launch preserves savePending and unsaved");
        check(sameAttempt(st, fresh), "launch loads selected board");
        check(ui::cancelSelector(u) == ui::ACT_NONE &&
                  !ui::launchSelected(u, st),
              "selector actions ignored outside selector");
        ui::State s;
        ui::init(s, st, prog, 3);
        ui::openSelector(s);
        ui::moveGroup(s, 1);
        ui::moveGrid(s, 1, 0);
        check(s.selectedSlot == 12, "collection offset preserved in selector");
        check(ui::launchSelected(s, st) && st.slot == 12,
              "launch second selected board");
    }

    // syncWin: first completion sets savePending once; replay never does.
    {
        progress::Data prog{};
        game::State st;
        ui::State u;
        ui::init(u, st, prog, 0);
        st.won = true;
        ui::syncWin(u, st, prog);
        check(progress::solved(prog, 0), "first win recorded");
        check(u.savePending && u.winHandled,
              "first completion sets savePending and winHandled");
        check(!progress::recordWin(prog, 0),
              "repeat recordWin reports no new completion");
        ui::State replay = u;
        replay.winHandled = false;
        replay.savePending = false;
        ui::syncWin(replay, st, prog);
        check(!replay.savePending && replay.winHandled,
              "replay of solved slot never sets savePending");

        check(!game::undo(st) && st.won, "undo cannot reopen a solved level");
        ui::syncWin(u, st, prog);
        check(u.winHandled && u.savePending && progress::solved(prog, 0),
              "blocked undo preserves the pending completion");

        // Another unsolved slot does set savePending again.
        ui::State second;
        ui::init(second, st, prog, 1);
        st.won = true;
        ui::syncWin(second, st, prog);
        check(progress::solved(prog, 1) && second.savePending &&
                  second.winHandled,
              "new completion sets savePending");
    }

    // advanceWin walks within a collection only; offer a selector when the tier is complete.
    {
        progress::Data prog{};
        game::State st;
        ui::State u;
        ui::init(u, st, prog, 6);
        st.won = true;
        ui::syncWin(u, st, prog);
        check(ui::advanceWin(u, st, prog) == ui::ACT_NEXT &&
                  u.screen == ui::PLAY && u.currentSlot == 7 &&
                  st.slot == 7 && !st.won && !u.winHandled &&
                  u.savePending,
              "advance within story 6 -> 7");

        // Completing Tutorial opens the Medium selector.
        for (uint16_t s = 0; s < 6; ++s) progress::recordWin(prog, s);
        st.won = true;
        ui::syncWin(u, st, prog);
        check(ui::collectionComplete(prog, ui::GROUP_STORY) &&
                  !ui::collectionComplete(prog, ui::GROUP_MEDIUM) &&
                  !ui::allComplete(prog),
              "story done but medium remains");
        check(ui::advanceWin(u, st, prog) == ui::ACT_LEVEL_SELECT,
              "finishing tutorial collection presents medium choice");
        check(u.screen == ui::SELECTOR && u.group == ui::GROUP_MEDIUM &&
                  u.selectedSlot == 8,
              "tutorial completion opens medium selector at first unsolved");
        check(!progress::solved(prog, 8),
              "advancing story never auto-completes medium");

        // Medium starts independently and advances within Medium.
        progress::Data bp{};
        game::State bst;
        ui::State bu;
        ui::init(bu, bst, bp, 8);
        bst.won = true;
        ui::syncWin(bu, bst, bp);
        check(ui::advanceWin(bu, bst, bp) == ui::ACT_NEXT &&
                  bu.screen == ui::PLAY && bu.currentSlot == 9 &&
                  bst.slot == 9 && !bst.won && !bu.winHandled &&
                  bu.savePending,
              "advance within medium 8 -> 9");

        // Skips already solved slots within Story.
        progress::Data skip{};
        progress::recordWin(skip, 1);
        progress::recordWin(skip, 2);
        progress::recordWin(skip, 3);
        game::State sts;
        ui::State us;
        ui::init(us, sts, skip, 0);
        sts.won = true;
        ui::syncWin(us, sts, skip);
        check(ui::advanceWin(us, sts, skip) == ui::ACT_NEXT &&
                  us.currentSlot == 4 && sts.slot == 4,
              "advance skips solved story slots");

        // Wrap to first unsolved within Super Expert (249 -> 49) after Super Expert wrap.
        progress::Data wrap{};
        for (uint16_t s = 50; s < progress::SLOT_COUNT; ++s) {
            progress::recordWin(wrap, s);
        }
        game::State stw;
        ui::State uw;
        ui::init(uw, stw, wrap, 249);
        stw.won = true;
        ui::syncWin(uw, stw, wrap);
        check(ui::advanceWin(uw, stw, wrap) == ui::ACT_NEXT &&
                  uw.currentSlot == 49 && stw.slot == 49,
              "Super Expert advance wraps to first unsolved slot 49");

        // Last Super Expert slot with Super Expert complete stays in Super Expert selector.
        progress::Data superDone{};
        for (uint16_t s = 8; s <= 249; ++s) {
            progress::recordWin(superDone, s);
        }
        game::State stb;
        ui::State ub;
        ui::init(ub, stb, superDone, 249);
        stb.won = true;
        ui::syncWin(ub, stb, superDone);
        check(ui::advanceWin(ub, stb, superDone) ==
                  ui::ACT_LEVEL_SELECT,
              "Super Expert completion returns level select when story incomplete");
        check(ub.screen == ui::SELECTOR && ub.group == ui::GROUP_SUPER &&
                  ub.selectedSlot == 249 && ub.currentSlot == 249 &&
                  stb.slot == 249,
              "Super Expert completion stays in Super Expert selector");

        // Final victory: all 250 complete -> selector, ACT_COMPLETE.
        progress::Data full{};
        for (uint16_t s = 0; s < progress::SLOT_COUNT - 1; ++s) {
            progress::recordWin(full, s);
        }
        game::State stf;
        ui::State uf;
        ui::init(uf, stf, full, 249);
        stf.won = true;
        ui::syncWin(uf, stf, full);
        check(ui::allComplete(full) && uf.savePending,
              "final slot completion completes campaign");
        check(ui::advanceWin(uf, stf, full) == ui::ACT_COMPLETE &&
                  uf.screen == ui::SELECTOR &&
                  uf.group == ui::GROUP_SUPER && uf.selectedSlot == 249 &&
                  uf.currentSlot == 249 && stf.slot == 249 && stf.won,
              "final victory advance opens selector with ACT_COMPLETE");
        check(uf.savePending, "final victory preserves savePending");

        // advanceWin ignored when not in PLAY or not won.
        check(ui::advanceWin(uf, stf, full) == ui::ACT_NONE,
              "advance ignored in selector");
        game::State stn;
        ui::State un;
        ui::init(un, stn, prog, 0);
        check(ui::advanceWin(un, stn, prog) == ui::ACT_NONE,
              "advance ignored without victory");
        stn.won = true;
        ui::openPause(un);
        check(ui::advanceWin(un, stn, prog) == ui::ACT_NONE,
              "advance ignored in pause");
    }

    // nextUnsolvedInCollection direct checks and sentinel.
    {
        progress::Data prog{};
        check(ui::nextUnsolvedInCollection(prog, ui::GROUP_STORY, 0) == 1,
              "collection next skips current from");
        check(ui::nextUnsolvedInCollection(prog, ui::GROUP_STORY, 7) == 0,
              "collection next wraps within story");
        check(ui::nextUnsolvedInCollection(prog, ui::GROUP_SUPER, 249) == 49,
              "collection next wraps within Super Expert");
        for (uint16_t s = 0; s < 8; ++s) progress::recordWin(prog, s);
        check(ui::nextUnsolvedInCollection(prog, ui::GROUP_STORY, 7) ==
                  0xFF,
              "collection next returns sentinel when collection done");
        check(ui::nextUnsolvedInCollection(prog, ui::GROUP_SUPER, 249) == 49,
              "Super Expert unaffected by story completion");
    }

    // Lesson prompts: present, two lines, bounded, others null.
    for (uint16_t s = 0; s < 8; ++s) {
        const char* p = ui::lessonPrompt(s);
        check(p != nullptr && p[0] != 0, "lesson prompt present");
        if (p == nullptr) continue;
        const char* nl = std::strchr(p, '\n');
        check(nl != nullptr, "lesson prompt has two lines");
        if (nl == nullptr) continue;
        check(std::strchr(nl + 1, '\n') == nullptr,
              "lesson prompt has exactly two lines");
        const size_t first = static_cast<size_t>(nl - p);
        const size_t second = std::strlen(nl + 1);
        check(first > 0 && first <= 31, "lesson prompt line 1 length");
        check(second > 0 && second <= 31, "lesson prompt line 2 length");
    }
    check(ui::lessonPrompt(8) == nullptr ||
              ui::lessonPrompt(8)[0] == 0,
          "no prompt for Super Expert slot");
    check(ui::lessonPrompt(249) == nullptr ||
              ui::lessonPrompt(249)[0] == 0,
          "no prompt for Super Expert slot");
    check(ui::lessonPrompt(255) == nullptr ||
              ui::lessonPrompt(255)[0] == 0,
          "no prompt for selector slot");

    return fails;
}

}  // namespace ui_tests
