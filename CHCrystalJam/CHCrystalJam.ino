// CHCrystalJam: Coreward excavation rules on the CHGame board.
//
// D-pad walks or aims, A drills a cut, B undoes the last paid cut, Select
// toggles close/overview zoom, and a short Start release opens the pause menu
// (Resume, Restart, Level Select). Holding Start for 3 s still returns to the
// game menu through CHGame. Completion bits save to onboard flash only.
//
// The loop is the shape every CHGame game uses: logic, then gfx_wait() (the
// previous frame has finished going out), then drawing, then gfx_flushAsync()
// (DMA sends it while the next frame's logic runs).
#include <CHGame.h>

// Arduino's wiring macro collides with game::detail::bitSet().
#undef bitSet

#include "src/game.hpp"
#include "src/progress.hpp"
#include "src/ui.hpp"
#include "src/render.hpp"
#include "src/music.hpp"

#ifdef CH_STRESS_PACK
#include "tst/stress_pack.hpp"
#endif

#ifndef CH_START_SLOT
#define CH_START_SLOT 0
#endif

const uint32_t MAGIC = save::magic("CRJM");
const uint16_t WEB_PALETTE[16] = {0x012,0x123,0x235,0x458,0x758,0x4D9,0xA25,0xF46,0xC6F,0x16C,0x2CF,0xBFF,0x9AC,0xF93,0xFD5,0xFFE};

game::State st;
progress::Data prog;
ui::State uiState;
uint8_t cutFlash;  // transient visual timer, not part of game state
bool overview;     // session UI zoom state, outside game::State/progress/saves
bool saveFailed;   // session latch: never retry a failed save
const uint16_t *activePalette = PALETTE;

#ifdef CH_TEST_SAVE_FAIL
volatile uint32_t saveAttemptCount = 0;
#endif

#ifdef CH_STRESS_PACK
void loadStressSlot(uint8_t slot) {
    if (slot >= stress_pack::PACK_LEVEL_COUNT) slot = 0;
    game::load(st, stress_pack::PACK, stress_pack::PACK_SIZE,
               stress_pack::PACK_LEVEL_COUNT, slot);
    uiState.currentSlot = slot;
    game::refreshPreview(st);
}
#endif

music::Player player;

void setup() {
    chgame.boot();                      // buttons; START held 3 s returns to the menu
    dbg::begin("CHCrystalJam");
    gfx_begin(GFX_DIV2, GFX_12BPP);     // 128x128, 16 colours on screen
    pal::init(PALETTE);
    pal::setCycling(false);
    chgame.setFrameRate(60);
    // Allow the audio timer to preempt display conversion. At equal priority
    // a DMA chunk can hold off multiple 48 kHz updates, stretching the music.
    NVIC_SetPriority(DMA1_Channel3_IRQn, 0x80);
    atmfx::begin();

    bool loaded = save::load(MAGIC, progress::SAVE_VERSION, prog);
    progress::boot(prog, loaded);
    if (!loaded) {
        progress::LegacyData old;
        if (save::load(MAGIC, 2, old)) progress::migrate(prog, old);
    }
    const uint8_t startSlot =
        progress::nextUnsolved(prog, progress::SELECTOR,
                               levels::slotCount());

#ifdef CH_STRESS_PACK
    ui::init(uiState, st, prog, 0);
    loadStressSlot(static_cast<uint8_t>(CH_START_SLOT));
#else
    ui::init(uiState, st, prog, startSlot);
    ui::startSplash(uiState);
    game::refreshPreview(st);
#endif

    cutFlash = 0;
    overview = false;
    saveFailed = false;

#ifdef CH_STRESS_PACK
    player.update(music::Mode::Gameplay);
#else
    player.update(music::Mode::Menu);
#endif
}

void loop() {
    dbg::poll();
    if (!chgame.nextFrame()) return;

    // Logic.
    chgame.pollButtons();

    const uint8_t cutsBefore = st.cutCount;
    const uint8_t screenBefore = uiState.screen;
    bool changed = false;

    if (uiState.screen == ui::SPLASH) {
        ui::finishSplash(uiState, prog, chgame.justPressedMask() != 0);
    } else if (uiState.screen == ui::MENU) {
        if (chgame.repeat(UP_BUTTON, 18, 6) || chgame.repeat(LEFT_BUTTON, 18, 6))
            ui::moveMenu(uiState, -1);
        else if (chgame.repeat(DOWN_BUTTON, 18, 6) ||
                 chgame.repeat(RIGHT_BUTTON, 18, 6))
            ui::moveMenu(uiState, 1);
        if (chgame.justPressed(A_BUTTON))
            ui::confirmMenu(uiState, prog, player.muted);
        else if (chgame.justPressed(B_BUTTON))
            ui::cancelMenu(uiState);
    } else if (uiState.screen == ui::PLAY) {
        // Select edge toggles zoom once per press; held repeat and release
        // ignored. Only active in PLAY; preserved across all other screens.
        if (chgame.justPressed(SELECT_BUTTON)) overview = !overview;

        // D-pad with repeat: one direction per frame, fixed priority.
        if (chgame.repeat(RIGHT_BUTTON, 18, 6)) {
            game::pressDir(st, game::RIGHT);
            changed = true;
        } else if (chgame.repeat(LEFT_BUTTON, 18, 6)) {
            game::pressDir(st, game::LEFT);
            changed = true;
        } else if (chgame.repeat(DOWN_BUTTON, 18, 6)) {
            game::pressDir(st, game::DOWN);
            changed = true;
        } else if (chgame.repeat(UP_BUTTON, 18, 6)) {
            game::pressDir(st, game::UP);
            changed = true;
        }

        if (chgame.justPressed(A_BUTTON)) {
            if (st.won) {
                const ui::Action act =
                    ui::advanceWin(uiState, st, prog);
                if (act == ui::ACT_NEXT) {
#ifdef CH_STRESS_PACK
                    loadStressSlot(uiState.currentSlot);
#else
                    game::refreshPreview(st);
#endif
                    cutFlash = 0;
                } else if (act == ui::ACT_COMPLETE ||
                           act == ui::ACT_LEVEL_SELECT) {
                    cutFlash = 0;
                }
            } else {
                const game::Target cutTarget = game::target(st);
                game::pressA(st);
                if (st.cutCount > cutsBefore) {
                    render_detail::lastCutTile = cutTarget.tile;
                    cutFlash = 10;
                }
            }
            changed = true;
        }

        if (!st.won && chgame.justPressed(B_BUTTON)) {
            if (game::undo(st)) cutFlash = 0;
            changed = true;
        }

        // Short Start release opens pause. Press and hold are ignored here;
        // CHGame handles the 3 s START hold before we see a release.
        if (chgame.justReleased(START_BUTTON)) {
            ui::openPause(uiState);
        }
    } else if (uiState.screen == ui::PAUSE) {
        if (chgame.justPressed(SELECT_BUTTON)) player.muted = !player.muted;
        if (chgame.justPressed(LEFT_BUTTON)) player.step(-1);
        if (chgame.justPressed(RIGHT_BUTTON)) player.step(1);
        // Pause: Up/Down with repeat moves the highlight; A confirms; B resumes.
        if (chgame.repeat(UP_BUTTON, 18, 6)) {
            ui::movePause(uiState, -1);
        } else if (chgame.repeat(DOWN_BUTTON, 18, 6)) {
            ui::movePause(uiState, 1);
        }
        if (chgame.justPressed(A_BUTTON)) {
            const ui::Action act = ui::confirmPause(uiState, st);
            if (act == ui::ACT_RESTART) {
                cutFlash = 0;
                changed = true;
            }
        } else if (chgame.justPressed(B_BUTTON)) {
            ui::cancelPause(uiState);
        }
    } else if (uiState.screen == ui::SELECTOR) {
        if (chgame.repeat(LEFT_BUTTON, 18, 6))
            ui::moveGrid(uiState, -1, 0);
        else if (chgame.repeat(RIGHT_BUTTON, 18, 6))
            ui::moveGrid(uiState, 1, 0);
        else if (chgame.repeat(UP_BUTTON, 18, 6))
            ui::moveGrid(uiState, 0, -1);
        else if (chgame.repeat(DOWN_BUTTON, 18, 6))
            ui::moveGrid(uiState, 0, 1);
        if (chgame.justPressed(A_BUTTON)) {
            if (ui::launchSelected(uiState, st)) {
#ifdef CH_STRESS_PACK
                loadStressSlot(uiState.currentSlot);
#else
                game::refreshPreview(st);
#endif
                cutFlash = 0;
            }
        } else if (chgame.justPressed(B_BUTTON))
            ui::cancelSelector(uiState);
    }

    // Consume the press/release that changed screens so it cannot act again.
    if (uiState.screen != screenBefore)
        chgame.clearButtonState();

    // Record first completion only; undo never reverts progress.
    ui::syncWin(uiState, st, prog);

    if (changed)
        game::refreshPreview(st);
    if (cutFlash > 0)
        cutFlash--;

    pal::tick();

    // Drawing.
    gfx_wait();
    const bool opening = uiState.screen == ui::SPLASH || uiState.screen == ui::MENU;
    const bool gameplay = uiState.screen == ui::PLAY || uiState.screen == ui::PAUSE;
    const uint16_t *palette = opening ? render_detail::opening::palette :
                              gameplay ? WEB_PALETTE : PALETTE;
    if (palette != activePalette) {
        pal::init(palette);
        pal::setCycling(false);
        activePalette = palette;
    }

    // One store attempt per first completion, between gfx_wait() and the next
    // flush. Failure keeps RAM progress, shows UNSAVED, and latches off retries.
    if (uiState.savePending) {
        uiState.savePending = false;
        if (saveFailed) {
            uiState.unsaved = true;
        } else {
#ifdef CH_TEST_SAVE_FAIL
            saveAttemptCount++;
            saveFailed = true;
            uiState.unsaved = true;
#else
            bool stored = false;
            if (save::available()) {
                stored = save::store(MAGIC, progress::SAVE_VERSION, prog);
            }
            if (stored) {
                uiState.unsaved = false;
            } else {
                saveFailed = true;
                uiState.unsaved = true;
            }
#endif
        }
    }

    player.update(uiState.screen == ui::PLAY ? music::Mode::Gameplay : music::Mode::Menu);
    pal::commit();
    drawScreen(st, cutFlash, overview, uiState, prog,
               music::playlist[player.selected].name, player.muted);
    gfx_flushAsync();
}
