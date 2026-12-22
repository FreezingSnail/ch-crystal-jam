#pragma once

#include "vendor/AtmFx/AtmFx.h"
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

// Round three minutes at the tracker’s 2 kHz clock to whole arrangements.
constexpr uint8_t loopsFor(uint32_t ticks) {
    return (180u * 2000u + ticks / 2) / ticks;
}

static const Song playlist[] = {
    {"DRIFT", drift, sizeof drift, loopsFor(driftTicks)},
    {"STRATA", strata, sizeof strata, loopsFor(strataTicks)},
    {"SHAFT", shaft, sizeof shaft, loopsFor(shaftTicks)},
    {"CASCADE", cascade, sizeof cascade, loopsFor(cascadeTicks)},
    {"BASALT", basalt, sizeof basalt, loopsFor(basaltTicks)},
    {"PIVOT", pivot, sizeof pivot, loopsFor(pivotTicks)},
    {"PRISM", prism, sizeof prism, loopsFor(prismTicks)},
    {"FACET", facet, sizeof facet, loopsFor(facetTicks)},
    {"AUGER", auger, sizeof auger, loopsFor(augerTicks)},
    {"MAGMA", magma, sizeof magma, loopsFor(magmaTicks)},
    {"RATCHET", ratchet, sizeof ratchet, loopsFor(ratchetTicks)},
};
constexpr uint8_t count = sizeof playlist / sizeof playlist[0];

// Title music loops independently of the gameplay selection.
constexpr uint8_t titleIndex = count;
static const Song title = {"COREWARD", coreward, sizeof coreward, 0};
enum class Mode : uint8_t { Menu, Gameplay };
struct Player {
    uint8_t selected = 0;
    uint8_t loaded = count + 1;
    bool muted = false;
    bool started = false;
    uint8_t completedLoops = 0;

    void step(int direction) {
        selected = (selected + count + direction) % count;
    }

    // Call between display transfers. Check before reading the cue so the
    // timer cannot lose a new end-of-arrangement cue to a read of zero.
    void update(Mode mode) {
        // Once a puzzle starts, all screens share the same playhead.
        if (mode == Mode::Gameplay) started = true;
        if (muted) {
            if (!atmfx::isPaused()) atmfx::pause();
            return;
        }
        if (selected == loaded && atm_synth_check_cue(1)) {
            atmfx::cue();
            if (++completedLoops >= playlist[selected].loops) step(1);
        }
        const uint8_t target = started ? selected : titleIndex;
        if (loaded != target) {
            const Song &s = target == titleIndex ? title : playlist[target];
            if (atmfx::playTracker(s.score, s.bytes)) {
                loaded = target;
                completedLoops = 0;
            }
        } else if (atmfx::isPaused()) {
            atmfx::resume();
        }
    }
};
}  // namespace music
