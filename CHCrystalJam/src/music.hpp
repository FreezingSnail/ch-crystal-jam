#pragma once

#include "vendor/AtmFx/AtmFx.h"
#include "vendor/AtmFx/atmfx/mixer.h"
#ifdef CH_MUSIC_GENERATED
#include "generated_scores.hpp"
#include "generated_title.hpp"
#elif defined(CH_MUSIC_ORIGINAL)
#include "music/title.hpp"
#include "music/drift.hpp"
#include "music/themes.hpp"
#include "music/shaft.hpp"
#include "music/strata.hpp"
#include "music/prism.hpp"
#include "music/facet.hpp"
#else
#include "optimized/generated_scores.hpp"
#include "optimized/generated_title.hpp"
#endif

namespace music {
struct Song {
    const char *name;
    const uint8_t *score;
    uint16_t bytes;
    uint8_t loops;
};

// Round two minutes at the tracker’s 2 kHz clock to whole arrangements.
constexpr uint8_t loopsFor(uint32_t ticks) {
    return (120u * 2000u + ticks / 2) / ticks;
}

static const Song playlist[] = {
    {"DRIFT", drift, sizeof drift, loopsFor(driftTicks)},
    {"MAGMA", magma, sizeof magma, loopsFor(magmaTicks)},
    {"PRISM", prism, sizeof prism, loopsFor(prismTicks)},
    {"SHAFT", shaft, sizeof shaft, loopsFor(shaftTicks)},
    {"BASALT", basalt, sizeof basalt, loopsFor(basaltTicks)},
    {"RATCHET", ratchet, sizeof ratchet, loopsFor(ratchetTicks)},
    {"STRATA", strata, sizeof strata, loopsFor(strataTicks)},
    {"FACET", facet, sizeof facet, loopsFor(facetTicks)},
    {"CASCADE", cascade, sizeof cascade, loopsFor(cascadeTicks)},
    {"AUGER", auger, sizeof auger, loopsFor(augerTicks)},
};
constexpr uint8_t count = sizeof playlist / sizeof playlist[0];

// Title music loops independently of the gameplay selection.
constexpr uint8_t titleIndex = count;
static const Song title = {"COREWARD", coreward, sizeof coreward, 0};
enum class Mode : uint8_t { Menu, Gameplay };
struct Player {
    uint32_t rng = 0;
    uint16_t played = 0;
    uint8_t selected = 0;
    uint8_t loaded = count + 1;
    bool muted = false;
    bool started = false;
    bool shuffle = true;

    void step(int direction) {
        selected = (selected + count + direction) % count;
    }

    void shuffleNext() {
        if (played == (1u << count) - 1) played = 0;
        do {
            rng = rng * 1664525u + 1013904223u;
            selected = (rng >> 16) % count;
        } while (selected == loaded || (played & (1u << selected)));
    }

    void nextTrack() {
        if (shuffle) shuffleNext();
        else selected = (selected + 1) % count;
    }

    // A soft two-note accent mixed independently of the tracker voices.
    void victory() {
        if (!muted && !atmfx::isPaused()) atmfx_accent_start(ATMFX_ACCENT_WIN);
    }

    void click() { if (!muted && !atmfx::isPaused()) atmfx_accent_start(ATMFX_ACCENT_CLICK); }
    void gemChime() { if (!muted && !atmfx::isPaused()) atmfx_accent_start(ATMFX_ACCENT_GEM); }
    void undoChime() { if (!muted && !atmfx::isPaused()) atmfx_accent_start(ATMFX_ACCENT_UNDO); }

    // Call between display transfers. The tracker mutes the final loop
    // at the boundary and leaves its cue latched until the next load.
    void update(Mode mode) {
        // Once a puzzle starts, all screens share the same playhead.
        if (!started && mode == Mode::Gameplay) {
            started = true;
            if (shuffle) shuffleNext();
            else selected = 0;
        }
        if (muted) {
            atmfx_accent_stop();
            if (!atmfx::isPaused()) atmfx::pause();
            return;
        }
        if (atmfx::isPaused()) atmfx_accent_stop();
        if (selected == loaded && !atmfx::isActive() && atm_synth_check_cue(1)) {
            nextTrack();
        }
        const uint8_t target = started ? selected : titleIndex;
        if (loaded != target) {
            atmfx_accent_stop();
            const Song &s = target == titleIndex ? title : playlist[target];
            if (atmfx::playTracker(s.score, s.bytes, s.loops)) {
                loaded = target;
                if (started) played |= 1u << target;
            }
        } else if (atmfx::isPaused()) {
            atmfx::resume();
        }
    }
};
}  // namespace music
