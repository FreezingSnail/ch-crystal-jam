// Measure the title theme while display DMA is active in the shipped cart.
#include "machine.h"
#include "loader.h"
#include <stdio.h>

static ChgMachine machine;

int main(int argc, char **argv) {
    if (argc != 3 || !(chg_board_choice = chg_board_find(argv[2]))) return 2;
    char error[512];
    chg_init(&machine);
    if (!chg_load_program(&machine, argv[1], error, sizeof error)) {
        fprintf(stderr, "%s\n", error);
        return 2;
    }
    chg_reset(&machine, true);

    const unsigned sample = CHG_HCLK / 16000;
    const unsigned carrier = sample / 3;
    unsigned duty = 0, intervals = 0, irregular = 0;
    uint64_t previous = 0;
    ChgBuzzer *b = &machine.buzzer;
    while (machine.cycles < 3 * CHG_HCLK) {
        chg_run(&machine, machine.cycles + CHG_HCLK / 100);
        while (b->tail != b->head) {
            const ChgBuzzState *s = &b->log[b->tail];
            b->tail = (b->tail + 1) % CHG_BUZZ_LOG;
            if (!s->pwm || s->high == duty) continue;
            duty = s->high;
            if (s->cycle < CHG_HCLK) continue; // skip boot
            if (previous) {
                // Equal samples need no duty change. Edges should still be
                // whole sample periods apart, within half a PWM cycle.
                unsigned phase = (s->cycle - previous) % sample;
                if (phase > carrier / 2 && phase < sample - carrier / 2)
                    ++irregular;
                ++intervals;
            }
            previous = s->cycle;
        }
    }
    printf("%s: %u of %u title duty intervals off cadence\n", argv[2], irregular, intervals);
    // Allow occasional long tracker ticks, but reject silence or sustained jitter.
    return intervals < 1000 || irregular * 20 > intervals;
}
