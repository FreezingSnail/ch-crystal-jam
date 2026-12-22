// Host tests for the pure Coreward rules, device pack, progress, UI and game.
// Run with `make test`.

#include <cstdio>

#include "game_tests.hpp"
#include "levels_tests.hpp"
#include "progress_tests.hpp"
#include "ui_tests.hpp"

int main() {
    int failures = 0;
    failures += levels_tests::run();
    failures += progress_tests::run();
    failures += game_tests::run();
    failures += ui_tests::run();
    std::printf("%s: %d failures\n", failures ? "FAIL" : "PASS", failures);
    return failures ? 1 : 0;
}
