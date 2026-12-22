// Render one arrangement and verify its repeat using the actual device mixer.
#include <cassert>
#include <cstdio>
#include <cstdlib>
#include <cctype>
#include <vector>
#include "music.hpp"
#include "vendor/AtmFx/atmfx/mixer.h"
#include "atmfx/stub_osc.h"

#ifndef MUSIC_TRACE_PREFIX
#define MUSIC_TRACE_PREFIX ""
#endif

using namespace music;
static const uint32_t lengths[] = {
    driftTicks, magmaTicks, prismTicks, shaftTicks, basaltTicks, ratchetTicks,
    strataTicks, facetTicks, cascadeTicks, augerTicks
};
static const char *names[] = {"drift", "magma", "prism", "shaft", "basalt", "ratchet",
                              "strata", "facet", "cascade", "auger"};

static_assert(magmaTicks == 24 * 96 * 29, "172.4 BPM at the 2 kHz control clock");
static_assert(cascadeTicks == 32 * 96 * 31 && augerTicks == 32 * 96 * 27,
              "32-bar Cascade and Auger");
static_assert(loopsFor(driftTicks) * driftTicks >= 240000 - driftTicks / 2 &&
              loopsFor(driftTicks) * driftTicks <= 240000 + driftTicks / 2,
              "rotation rounds to the nearest two minutes");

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
    const char *label = playlist[index].name;
    for (const char *ch = names[index]; *ch; ++ch)
        assert(*label++ == std::toupper(*ch));
    assert(!*label);
    const uint32_t ticks = lengths[index];
    const unsigned loops = playlist[index].loops;
    assert(loops*ticks >= 240000 - ticks/2 && loops*ticks <= 240000 + ticks/2);
    osc_stub_step_samples(ticks * OSC_ISR_PRESCALER_DIV);
    for (unsigned pass = 1; pass <= loops; ++pass) {
        player.update(Mode::Menu);
        assert(player.loaded == index && atmfx::isActive() && !atmfx::isPaused());
        osc_stub_step_samples(OSC_ISR_PRESCALER_DIV);
        assert(atm_synth_check_cue(1));
        if (pass == loops) {
            // No opening hit while the frame loop is busy with display DMA.
            assert(!atmfx::isActive());
            osc_stub_step_samples(OSC_SAMPLERATE / 50);
            for (int ch = 0; ch < 4; ++ch) assert(!osc_stub_params()[ch].vol);
        } else {
            // Leave the cue pending, as the game's frame loop does.
            assert(atmfx::isActive());
        }
        player.update(pass % 2 ? Mode::Gameplay : Mode::Menu);
        if (pass < loops) {
            assert(player.loaded == index && atm_synth_check_cue(1));
            osc_stub_step_samples((ticks - 1) * OSC_ISR_PRESCALER_DIV);
        }
    }
    assert(atmfx::isActive() && !atm_synth_check_cue(1));
    assert(player.loaded < count && player.loaded != index);
    if (!player.shuffle) assert(player.loaded == (index + 1) % count);
}

static uint8_t bootTrack(uint32_t firstPressMicros, bool shuffle = true) {
    Player boot;
    boot.shuffle = shuffle;
    boot.update(Mode::Menu);
    assert(boot.loaded == titleIndex && !boot.started);
    // This is the firmware path: the splash press writes micros() into rng,
    // then the first gameplay update selects and loads the initial song.
    boot.rng = firstPressMicros;
    boot.update(Mode::Gameplay);
    assert(boot.started && boot.loaded == boot.selected && boot.loaded < count);
    const uint8_t initial = boot.selected;
    if (!shuffle) assert(initial == 0);
    boot.update(Mode::Menu);
    assert(boot.loaded == initial && boot.selected == initial);
    return initial;
}

int main() {
    atmfx::begin();
    // The viewer needs two uninterrupted passes even for one-pass songs.
    for (unsigned i = 0; i < count; ++i) {
        assert(atmfx::playTracker(playlist[i].score, playlist[i].bytes));
        render(playlist[i], names[i], lengths[i]);
    }
    unsigned starts = 0;
    for (unsigned press = 200000; press < 4000000; press += 16667) {
        Player boot;
        boot.rng = press;
        boot.shuffleNext();
        starts |= 1u << boot.selected;
    }
    assert(starts == (1u << count) - 1);

    const uint8_t earlyPressTrack = bootTrack(200000);
    const uint8_t latePressTrack = bootTrack(1000000);
    assert(earlyPressTrack != latePressTrack);
    assert(bootTrack(200000) == earlyPressTrack);
    assert(bootTrack(200000, false) == 0 && bootTrack(1000000, false) == 0);

    Player player;
    player.update(Mode::Menu);
    assert(player.loaded == titleIndex && atmfx::isActive());
    render(title, "coreward", corewardTicks);
    osc_stub_step_samples(OSC_ISR_PRESCALER_DIV);
    assert(atm_synth_check_cue(1));
    player.update(Mode::Menu);
    assert(player.loaded == titleIndex && player.selected == 0);
    player.rng = 781234;
    player.muted = true;
    player.update(Mode::Menu);
    assert(atmfx::isPaused());
    osc_stub_step_samples(16000);
    for (int ch = 0; ch < 4; ++ch) assert(!osc_stub_params()[ch].vol);
    player.update(Mode::Gameplay);
    assert(player.shuffle);
    assert(atmfx::isPaused() && player.loaded == titleIndex);
    player.muted = false;
    player.update(Mode::Menu);
    assert(!atmfx::isPaused() && player.loaded == player.selected);
    player.update(Mode::Gameplay);
    const uint8_t victoryLoaded = player.loaded, victorySelected = player.selected;
    const uint16_t victoryPlayed = player.played;
    const struct osc_params victoryVoice = osc_params_array[0];
    player.victory();
    assert(player.loaded == victoryLoaded && player.selected == victorySelected &&
           player.played == victoryPlayed && !player.muted);
    assert(atmfx_accent_samples == OSC_SAMPLERATE / 10);
    for (unsigned sample = 0; sample < OSC_SAMPLERATE / 10; ++sample)
        (void)atmfx_mix_sample(osc_params_array, osc_pha_acc_array);
    assert(!atmfx_accent_samples && osc_params_array[0].phase_increment == victoryVoice.phase_increment &&
           osc_params_array[0].vol == victoryVoice.vol && osc_params_array[0].mod == victoryVoice.mod);
    player.click();
    assert(atmfx_accent_kind == ATMFX_ACCENT_CLICK && atmfx_accent_samples == OSC_SAMPLERATE / 32);
    player.gemChime();
    assert(atmfx_accent_kind == ATMFX_ACCENT_GEM && atmfx_accent_samples == OSC_SAMPLERATE / 20);
    player.undoChime();
    assert(atmfx_accent_kind == ATMFX_ACCENT_UNDO && atmfx_accent_samples == OSC_SAMPLERATE / 10);
    for (unsigned round = 0; round < 2; ++round) {
        unsigned heard = 0;
        for (unsigned i = 0; i < count; ++i) {
            unsigned index = player.loaded;
            assert(index < count && !(heard & (1u << index)));
            heard |= 1u << index;
            testPlayback(player, index);
        }
        assert(heard == (1u << count) - 1);
    }
    const unsigned current = player.loaded;
    const unsigned previous = (current + count - 1) % count;
    player.muted = true;
    const struct osc_params mutedVoice = osc_params_array[0];
    player.victory();
    assert(osc_params_array[0].phase_increment == mutedVoice.phase_increment &&
           osc_params_array[0].vol == mutedVoice.vol && !atmfx_accent_samples);
    player.click(); player.gemChime(); player.undoChime();
    assert(!atmfx_accent_samples);
    player.step(-1);
    player.update(Mode::Gameplay);
    assert(atmfx::isPaused() && player.selected == previous && player.loaded == current);
    player.muted = false;
    player.update(Mode::Gameplay);
    assert(!atmfx::isPaused() && player.loaded == previous);
    player.update(Mode::Menu);
    assert(player.loaded == previous && atmfx::isActive());
    player.step(1);
    player.update(Mode::Gameplay);
    assert(player.loaded == current && !atmfx::isPaused());
    testPlayback(player, current);
    assert(player.loaded != previous);

    Player ordered;
    ordered.shuffle = false;
    ordered.update(Mode::Menu);
    ordered.update(Mode::Gameplay);
    assert(ordered.loaded == 0 && ordered.selected == 0);
    testPlayback(ordered, 0);
    assert(ordered.loaded == 1 && ordered.selected == 1);
    ordered.shuffle = true;
    ordered.update(Mode::Menu);
    assert(ordered.loaded == 1);
    const unsigned firstShuffled = ordered.loaded;
    testPlayback(ordered, firstShuffled);
    assert(ordered.loaded != firstShuffled && ordered.loaded < count);
    puts("PASS: title loop, four voices, two-minute rotation, shuffle and ordered modes, toggling, manual skip and mute");
}
