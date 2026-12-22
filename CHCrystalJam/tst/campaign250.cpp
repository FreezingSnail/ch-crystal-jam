#include <cassert>
#include <iostream>
#include <string>
#include <vector>
#include "ui.hpp"

static void replay(game::State& s, unsigned slot, const std::string& route) {
    if (route == "-") return;
    assert(game::loadBuiltin(s, slot));
    for (char c : route) {
        const auto dir = std::string("URDL").find(c);
        assert(dir < 4);
        const auto before = s.pos;
        game::pressDir(s, static_cast<game::Dir>(dir));
        if (s.pos == before && !s.won) {
            game::refreshPreview(s);
            game::pressA(s);
            assert(s.pos != before);
            const auto after = s;
            assert(game::undo(s) && s.pos == before);
            game::pressA(s);
            assert(s.pos == after.pos && s.energy == after.energy && s.gemsLeft == after.gemsLeft);
            for (unsigned j = 0; j < s.cells; ++j) assert(s.board[j] == after.board[j]);
        }
    }
    assert(s.won && !s.gemsLeft);
}

int main() {
    game::State s{};
    ui::State u{};
    progress::Data p{};
    assert(levels::slotCount() == 250 && ui::groupCount(ui::GROUP_SUPER) == 201);
    for (unsigned i = 0; i < 250; ++i) {
        unsigned w, h, energy;
        std::string cells, route, alternate;
        assert(std::cin >> w >> h >> energy >> cells >> route >> alternate);
        assert(game::loadBuiltin(s, i));
        assert(s.width == w && s.height == h && s.energy == energy);
        assert(cells.size() == s.cells && cells.at(s.pos) == '@');
        for (unsigned j = 0; j < s.cells; ++j)
            assert(s.board[j] == std::string("@>d#srga.+otqw").find(cells[j] == '@' ? '.' : cells[j]));
        replay(s, i, route);
        replay(s, i, alternate);
        if (i < 249) assert(progress::recordWin(p, i));
    }
#ifndef CH_BUILTIN_ONLY
    std::vector<uint8_t> large;
    unsigned byte;
    while (std::cin >> byte) large.push_back(byte);
    assert(game::load(s, large.data(), large.size(), 1, 0));
    assert(s.cells == 900 && s.energy == 254 && s.gemsLeft == 3 && s.board[899] == levels::EXIT);
    game::pressDir(s, game::SE);
    assert(s.pos == 0 && s.aim <= game::LEFT);
    game::pressDir(s, game::RIGHT);
    game::refreshPreview(s);
    game::pressA(s);
    assert(s.energy == 252 && s.gemsLeft == 0 && s.pos == 1);
    assert(game::undo(s) && s.gemsLeft == 3 && s.energy == 254);
#endif
    assert(progress::nextUnsolved(p) == 249);
    ui::init(u, s, p, 248);
    ui::openSelector(u);
    ui::moveGrid(u, 1, 0);
    assert(u.selectedSlot == 249 && ui::selectorFirstRow(ui::groupIndexOfSlot(249), 6) == 30);
    assert(ui::launchSelected(u, s) && s.slot == 249);
    assert(progress::recordWin(p, 249) && ui::allComplete(p));
    assert(!progress::recordWin(p, 250) && progress::nextUnsolved(p) == progress::SELECTOR);
}
