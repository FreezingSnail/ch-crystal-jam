// Render one arrangement and verify its repeat using the actual device mixer.
#include <cassert>
#include <cstdio>
#include <cstdlib>
#include <vector>
#include "music.hpp"
#include "vendor/AtmFx/atmfx/mixer.h"
#include "atmfx/stub_osc.h"

#ifndef MUSIC_TRACE_PREFIX
#define MUSIC_TRACE_PREFIX ""
#endif

using namespace music;
static const uint32_t lengths[] = {
    driftTicks, strataTicks, shaftTicks, cascadeTicks, basaltTicks, pivotTicks,
    prismTicks, facetTicks, augerTicks, magmaTicks, ratchetTicks
};
static const char *names[] = {"drift", "strata", "shaft", "cascade", "basalt", "pivot",
                              "prism", "facet", "auger", "magma", "ratchet"};

static void render(const Song &song, const char *name, uint32_t ticks) {
    printf("%s: %u bytes, %.3f s\n", song.name, song.bytes, ticks / 2000.0);
    fflush(stdout);
    assert(ticks >= 60000 && ticks <= 120000);
    char path[64];
    snprintf(path, sizeof path, "%s%s.pcm", MUSIC_TRACE_PREFIX, name);
    FILE *out = fopen(path, "wb");
    snprintf(path, sizeof path, "%s%s.pcm.levels", MUSIC_TRACE_PREFIX, name);
    FILE *levels = fopen(path, "wb");
    assert(out && levels);
    fprintf(levels, "%u\n", song.bytes);
    std::vector<uint8_t> trace;
    unsigned voices = 0, silent = 0;
    for (uint32_t tick = 0; tick < ticks * 2; ++tick) {
        auto *params = osc_stub_params();
        for (int i = 0; i < OSC_ISR_PRESCALER_DIV; ++i) {
            osc_stub_step_samples(1);
            int sample = int(atmfx_mix_sample(params, osc_stub_phase_acc())) - 512;
            silent = sample ? 0 : silent + 1;
            assert(silent < OSC_SAMPLERATE * 2);
            if (tick < ticks) {
                int16_t pcm = sample * 64;
                fputc(uint8_t(pcm), out);
                fputc(uint16_t(pcm) >> 8, out);
            }
        }
        assert(atmfx::isActive());
        if (atmfx::cue() != (tick == ticks ? 1 : 0)) {
            fprintf(stderr, "%s unexpected cue timing at %u, expected %u\n", song.name, tick, ticks);
            std::abort();
        }
        for (int ch = 0; ch < 4; ++ch) {
            uint8_t volume = params[ch].vol;
            if (volume) voices |= 1u << ch;
            if (tick < ticks) {
                trace.push_back(volume);
                fputc(volume, levels);
            } else {
                assert(trace[(tick - ticks) * 4 + ch] == volume);
            }
        }
    }
    assert(voices == 15 && !ferror(out) && !ferror(levels));
    fclose(out);
    fclose(levels);
}

static void testPlayback(Player &player, unsigned index) {
    assert(player.loaded == index);
    render(playlist[index], names[index], lengths[index]);
    // render consumed the first cue and stopped one tick before the next.
    const uint32_t ticks = lengths[index];
    const unsigned loops = playlist[index].loops;
    assert(loops*ticks >= 360000 - ticks/2 && loops*ticks <= 360000 + ticks/2);
    for (unsigned loop = 0; loop < loops; ++loop) {
        player.update(Mode::Menu);
        assert(player.loaded == index && !atmfx::isPaused());
        osc_stub_step_samples(OSC_ISR_PRESCALER_DIV);
        player.update(loop % 2 ? Mode::Gameplay : Mode::Menu);
        if (loop + 1 == loops) break;
        assert(player.loaded == index && player.completedLoops == loop + 1);
        osc_stub_step_samples((ticks - 1) * OSC_ISR_PRESCALER_DIV);
    }
    assert(player.loaded == (index + 1) % count);
}

int main() {
    atmfx::begin();
    Player player;
    player.update(Mode::Menu);
    assert(player.loaded == titleIndex && atmfx::isActive());
    render(title, "coreward", corewardTicks);
    osc_stub_step_samples(OSC_ISR_PRESCALER_DIV);
    assert(atm_synth_check_cue(1));
    player.update(Mode::Menu);
    assert(player.loaded == titleIndex && player.selected == 0);
    player.muted = true;
    player.update(Mode::Menu);
    assert(atmfx::isPaused());
    osc_stub_step_samples(16000);
    for (int ch = 0; ch < 4; ++ch) assert(!osc_stub_params()[ch].vol);
    player.update(Mode::Gameplay);
    assert(atmfx::isPaused() && player.loaded == titleIndex);
    player.muted = false;
    player.update(Mode::Menu);
    assert(!atmfx::isPaused() && player.loaded == 0);
    player.update(Mode::Gameplay);
    for (unsigned i = 0; i < count; ++i) testPlayback(player, i);
    player.muted = true;
    player.step(-1);
    player.update(Mode::Gameplay);
    assert(atmfx::isPaused() && player.selected == count - 1);
    player.muted = false;
    player.update(Mode::Gameplay);
    assert(!atmfx::isPaused() && player.loaded == count - 1);
    player.update(Mode::Menu);
    assert(player.loaded == count - 1 && player.completedLoops == 0);
    player.update(Mode::Gameplay);
    assert(player.loaded == count - 1 && !atmfx::isPaused());
    puts("PASS: title loop and transitions, two loops per song, four voices, menu continuity, three-minute rotation, manual skip and mute");
}
