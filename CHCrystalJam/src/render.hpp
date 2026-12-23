#pragma once
// Device drawing only. Included by the .ino after <CHGame.h>.
// Reads game::State without modifying it; effects are a small scalar.

#include <CHGame.h>

// Arduino's wiring macro collides with game::detail::bitSet().
#undef bitSet

#include "game.hpp"
#include "ui.hpp"
#include "snailware.hpp"
#include "driller.hpp"
#include "tiles.hpp"

// Sixteen RGB444 colours, in palette index order.
enum : uint8_t {
    C_VOID = 0,
    C_WHITE = 1,
    C_TUNNEL = 2,
    C_TUNNEL_LT = 3,
    C_DIRT = 4,
    C_DIRT_LT = 5,
    C_STONE = 6,
    C_STONE_LT = 7,
    C_BASALT = 8,
    C_BASALT_LT = 9,
    C_BEDROCK = 10,
    C_GOLD = 11,
    C_SAPPHIRE = 12,
    C_RUBY = 13,
    C_EMERALD = 14,
    C_AMETHYST = 15,
};

inline constexpr uint16_t PALETTE[16] = {
    0x000,  // C_VOID
    0xFFF,  // C_WHITE
    0x112,  // C_TUNNEL: dark blue tunnel/background
    0x234,  // C_TUNNEL_LT
    0x852,  // C_DIRT
    0xB75,  // C_DIRT_LT
    0x778,  // C_STONE
    0xBBC,  // C_STONE_LT
    0x435,  // C_BASALT
    0x657,  // C_BASALT_LT
    0x311,  // C_BEDROCK
    0xFD2,  // C_GOLD
    0x28F,  // C_SAPPHIRE
    0xE23,  // C_RUBY
    0x1D6,  // C_EMERALD
    0xB4F,  // C_AMETHYST
};

namespace render_detail {

constexpr int TILE = 12;
constexpr int PLAY_Y = 15;
constexpr int PLAY_H = 96;  // 9 rows at 10 px
constexpr int VIEW_W = 9;   // close viewport columns at 12 px
constexpr int VIEW_H = 8;   // close viewport rows at 12 px
constexpr int CLOSE_X = 10; // browser close-view left margin
constexpr int CLOSE_Y = 15;
constexpr int OV_HUD = 8; // overview HUD rows y=0..7
constexpr int OV_Y = 8;   // known value: tests use OV_Y + 120 = 128
constexpr int OV_H = 120;
constexpr int MIN_SCALE = 4;

inline void corners(int x, int y, int size, int t, uint8_t c) {
    gfx_hline(x, y, t, c);
    gfx_vline(x, y, t, c);
    gfx_hline(x + size - t, y, t, c);
    gfx_vline(x + size - 1, y, t, c);
    gfx_hline(x, y + size - 1, t, c);
    gfx_vline(x, y + size - t, t, c);
    gfx_hline(x + size - t, y + size - 1, t, c);
    gfx_vline(x + size - 1, y + size - t, t, c);
}

inline void drawTile(int x, int y, uint8_t tile, bool exitOpen,
                     uint16_t cell, uint8_t tick, int size = 12) {
    if (tile == levels::TUNNEL || tile == levels::START) return;
    int index = tileFirst[tile];
    // Tick 160 selects the static front faces in the paused overview.
    const bool spin = index >= 7 && tick < 160;
    if (spin) index += gemTurn[((cell * 7 + tick) / 5) & 15];
    if (tile == levels::EXIT && exitOpen && tick < 160) index += (tick / 5) % 3;
    const uint8_t *frame = tileFrames[tileMap[index]];
    const int n = size - 1;
    const int inset = size == 12;
    for (int j = 0; j < n; ++j) {
        const int row = (j*11+5)/n;
        for (int i = 0; i < n; ++i) {
            const int pos = row*11 + (i*11+5)/n;
            const int shade = (frame[pos/4] >> (2*(pos&3))) & 3;
            const int color = tilePalette[tile][shade];
            if (color) gfx_pixel(x+i+inset, y+j+inset,
                tile == levels::EXIT && !exitOpen && color == 5 ? 12 : color);
        }
    }
    // Use a different stagger so highlights catch different facets across the board.
    if (spin && (cell * 11 + tick) % 160 < 4) {
        gfx_hline(x+2, y+4, 5, 15);
        gfx_vline(x+4, y+2, 5, 15);
    }
}

inline const char* tileName(uint8_t tile) {
    switch (tile) {
        case levels::DIRT: return "DIRT";
        case levels::STONE: return "STONE";
        case levels::BASALT: return "BASALT";
        case levels::BEDROCK: return "BEDROCK";
        case levels::SAPPHIRE: return "SAPPHIRE";
        case levels::RUBY: return "RUBY";
        case levels::EMERALD: return "EMERALD";
        case levels::AMETHYST: return "AMETHYST";
        case levels::TOPAZ: return "TOPAZ";
        case levels::QUARTZ: return "ROSE QUARTZ";
        case levels::AQUAMARINE: return "AQUAMARINE";
        case levels::EXIT: return "EXIT";
        case levels::TUNNEL: return "TUNNEL";
        default: return "?";
    }
}

inline void drawRig(int x, int y, uint8_t aim, uint8_t bitPhase) {
    for (int i = 0; i < 121; ++i) {
        int color = (rigPixels[i/2] >> (4*(i&1))) & 15;
        if (!color) continue;
        int u = i%11 - 5, v = i/11 - 5;
        if (u < -1 && (bitPhase & 1))
            color = color == 12 ? 15 : 12;
        if (aim == game::RIGHT || aim == game::DOWN) u = -u;
        gfx_pixel(x + 6 + (aim & 1 ? u : v), y + 6 + (aim & 1 ? v : u), color);
    }
}

inline void drawRigSmall(int x, int y, int s, uint8_t aim) {
    if (s < 2) return;
    const int r = (s - 2) / 2, cx = x + r, cy = y + r;
    gfx_fillRect(cx - r, cy - r, 2 * r + 1, 2 * r + 1, 13);
    gfx_fillRect(cx - r + 1, cy - 1, 2 * r - 1, 3, 0);
    gfx_hline(cx - r + 1, cy, 2 * r - 1, 15);
    (void)aim;
}

inline uint8_t formatStatus(const game::State &s, char *buf) {
    char *p = buf;
    uint8_t rowColor = C_WHITE;
    if (s.won) {
        p = fmtStr(p, "SOLVED");
        rowColor = C_GOLD;
    } else if (s.msg == game::MSG_BEDROCK) {
        p = fmtStr(p, "BEDROCK");
        rowColor = C_RUBY;
    } else if (s.msg == game::MSG_NEED_ENERGY) {
        p = fmtStr(p, "NEED ");
        p = fmtInt(p, s.msgArg);
        p = fmtStr(p, " ENERGY");
        rowColor = C_RUBY;
    } else if (s.msg == game::MSG_COLLECT_ALL) {
        p = fmtStr(p, "COLLECT ALL GEMS");
        rowColor = C_GOLD;
    } else if (s.msg == game::MSG_NO_CUTS) {
        p = fmtStr(p, "NO CUTS TO UNDO");
        rowColor = C_STONE_LT;
    } else {
        const game::Target t = game::target(s);
        p = fmtStr(p, tileName(t.tile));
        if (t.cost > 0 && t.cost < 0xFF) {
            *p++ = ' ';
            p = fmtInt(p, t.cost);
        }
        rowColor = C_WHITE;
    }
    *p = 0;
    return rowColor;
}

inline uint16_t previewHits(const game::State &s);

inline void drawHud(const game::State &s, uint32_t frame) {
    char buf[32];
    char *p = buf;
    p = fmtStr(p, "ENERGY "); p = fmtInt(p, s.energy); *p = 0;
    const uint8_t energyInk = s.gemsLeft && s.energy <= 1 && (frame & 15u) < 8
                                  ? 7 : 14;
    text35(3, 3, buf, energyInk);

    p = buf;
    p = fmtStr(p, ui::groupTitle(ui::groupOfSlot(s.slot))); *p++ = ' ';
    p = fmtInt(p, ui::profileNumber(s.slot)); *p = 0;
    text35((128 - text35Width(buf)) / 2, 3, buf, 5);

    p = buf;
    p = fmtStr(p, "GEMS ");
    p = fmtInt(p, s.gemsLeft);
    *p = 0;
    text35(125 - text35Width(buf), 3, buf, 11);

    const game::Target t = game::target(s);
    if (s.msg != game::MSG_NONE || s.won) {
        formatStatus(s, buf);
    } else if (t.cost == 0xFF) {
        *fmtStr(buf, "BEDROCK") = 0;
    } else if (!t.cost) {
        *fmtStr(buf, "MOVE FREE") = 0;
    } else {
        p = fmtStr(buf, "A "); p = fmtStr(p, tileName(t.tile));
        p = fmtStr(p, " COST "); p = fmtInt(p, t.cost);
        if (game::isGem(t.tile)) {
            p = fmtStr(p, s.slot < ui::starts[ui::GROUP_EXPERT] ? " GEMS " : " CLEAR ");
            p = fmtInt(p, previewHits(s));
        }
        *p = 0;
    }
    text35((128 - text35Width(buf)) / 2, 113, buf, 15);
    const char *hint = s.won ? "A CONTINUE"
                             : s.gemsLeft == 0 ? "REACH THE GREEN EXIT"
                                               : "B UNDO  SELECT MAP  START PAUSE";
    text35((128 - text35Width(hint)) / 2, 122, hint,
           s.gemsLeft == 0 ? 5 : 12);
}

inline uint16_t previewHits(const game::State &s) {
    uint16_t hits = 0;
    for (uint16_t i = 0; i < s.previewCount; ++i) {
        const uint16_t cell = static_cast<uint16_t>(s.queue[i] >> 3);
        if (cell >= s.cells) continue;
        const uint8_t tile = s.board[cell];
        // Expert and later include excavated terrain in the preview total.
        if (game::isGem(tile) || (s.slot >= ui::starts[ui::GROUP_EXPERT] &&
            (tile == levels::DIRT || tile == levels::STONE || tile == levels::BASALT)))
            hits++;
    }
    return hits;
}

inline constexpr bool overviewFits(const game::State &s) {
    if constexpr (levels::BUILTIN_ONLY) return true;
    return static_cast<int>(s.width) * MIN_SCALE <= 124 &&
           static_cast<int>(s.height) * MIN_SCALE <= 104;
}

inline void drawHudOverview(const game::State &s) {
    char buf[32]; char *p=buf;
    const bool fits = overviewFits(s);
    if(fits){
        p=fmtStr(p,"ENERGY ");p=fmtInt(p,s.energy);*p=0;
        text35(3,3,buf,14);
        const char *title="FULL MAP";text35((128-text35Width(title))/2,3,title,15);
        p=buf;p=fmtStr(p,"GEMS ");p=fmtInt(p,s.gemsLeft);*p=0;
        text35(125-text35Width(buf),3,buf,11);
        text35((128-text35Width("SELECT BACK TO DRILL"))/2,120,"SELECT BACK TO DRILL",14);
    }else{
        p=buf;p=fmtStr(p,"E ");p=fmtInt(p,s.energy);*p++=' ';
        p=fmtStr(p,ui::profileShort(s.slot));p=fmtInt(p,ui::profileNumber(s.slot));*p++=' ';
        p=fmtStr(p,"G ");p=fmtInt(p,s.gemsLeft);*p++=' ';p=fmtStr(p,"H ");p=fmtInt(p,previewHits(s));*p=0;
        text35(2,1,buf,11);formatStatus(s,buf);text35(126-text35Width(buf),1,buf,15);
        gfx_hline(0,OV_HUD-1,128,2);
    }
}

inline void drawWinOverlay(const ui::State &uiState,
                           const progress::Data &prog, uint32_t frame, bool perfect,
                           bool web = false) {
    const uint8_t gold = web ? 11 : C_GOLD, white = web ? 14 : C_WHITE;
    const int px = 10;
    const int py = 40;
    panel(px, py, 108, 46, 4, C_TUNNEL, gold);
    const char *title = perfect ? "PERFECT" : "SOLVED";
    const int rise = frame < 5 ? 4 - static_cast<int>(frame) : 0;
    text35x2(px + (108 - text35x2Width(title)) / 2, py + 7 - rise, title, gold);
    if (frame % 12 < 6) {
        gfx_pixel(px + 8, py + 10 - rise, gold);
        gfx_pixel(px + 99, py + 10 - rise, gold);
    }
    if (ui::allComplete(prog)) {
        const char *line = "CAMPAIGN COMPLETE";
        text35(px + (108 - text35Width(line)) / 2, py + 23, line, gold);
    } else if (ui::collectionComplete(
                   prog, ui::groupOfSlot(uiState.currentSlot))) {
        const char *line = "TIER COMPLETE";
        text35(px + (108 - text35Width(line)) / 2, py + 23, line, gold);
    } else {
        const char *next = "A NEXT";
        text35(px + (108 - text35Width(next)) / 2, py + 27, next, white);
        return;
    }
    const char *select = "A LEVEL SELECT";
    text35(px + (108 - text35Width(select)) / 2, py + 34, select, white);
}

inline void drawPauseOverlay(const ui::State &uiState, const char *song, bool muted,
                             const uint8_t *levels) {
    constexpr uint8_t gold = 14, white = 15, tunnel = 1, tunnelLight = 2, stone = 3;
    const int px = 22;
    const int py = 18;
    const int pw = 84;
    const int ph = 92;
    panel(px, py, pw, ph, 4, tunnel, gold);
    const char *title = "PAUSED";
    text35x2(px + (pw - text35x2Width(title)) / 2, py + 7, title, gold);
    const char *opts[3] = {"RESUME", "RESTART", "LEVEL SELECT"};
    for (uint8_t i = 0; i < 3; ++i) {
        const int y = py + 25 + static_cast<int>(i) * 11;
        const bool selected = uiState.pauseIndex == i;
        if (selected) {
            gfx_fillRect(px + 4, y - 2, pw - 8, 9, tunnelLight);
            gfx_rect(px + 4, y - 2, pw - 8, 9, gold);
        }
        text35(px + (pw - text35Width(opts[i])) / 2, y, opts[i],
               selected ? gold : white);
    }
    gfx_hline(px + 5, py + 58, pw - 10, stone);
    for (int i = 0; i < 4; ++i) {
        gfx_vline(px + 7 + i, py + 66 - i, 1 + 2 * i, gold);
        gfx_vline(px + pw - 8 - i, py + 66 - i, 1 + 2 * i, gold);
    }
    text35(px + (pw - text35Width(song)) / 2, py + 64, song, white);
    const char *toggle = muted ? "SELECT UNMUTE" : "SELECT MUTE";
    text35(px + (pw - text35Width(toggle)) / 2, py + 77, toggle, gold);
    for (uint8_t ch = 0; ch < 4; ++ch) {
        const int x = px + 17 + ch * 14;
        gfx_rect(x, py + 85, 10, 5, stone);
        const uint8_t height = levels[ch] ? (levels[ch] + 31) / 32 : 0;
        if (height) gfx_fillRect(x + 1, py + 89 - height, 8, height, gold);
    }
}

inline void drawUnsavedIndicator(const ui::State &uiState, bool web = false) {
    if (!uiState.unsaved) return;
    const char *msg = "UNSAVED";
    const int w = text35Width(msg);
    const int x = 124 - w;
    const int y = 118;
    gfx_fillRect(x - 2, y - 2, w + 4, 9, C_TUNNEL);
    const uint8_t red = web ? 7 : C_RUBY;
    gfx_rect(x - 2, y - 2, w + 4, 9, red);
    text35(x, y, msg, red);
}

inline void drawSelectorScreen(const ui::State &uiState,
                               const progress::Data &prog) {
    char buf[32];
    char *p = buf;
    const uint8_t g =
        uiState.group < ui::GROUP_COUNT ? uiState.group : 0;
    const uint8_t count = ui::groupCount(g);
    const uint8_t selectedIndex =
        ui::groupIndexOfSlot(uiState.selectedSlot);
    const uint8_t position =
        selectedIndex == 0xFF ? 0
                              : static_cast<uint8_t>(selectedIndex + 1);

    p = fmtStr(p, ui::groupTitle(g));
    *p++ = ' ';
    p = fmtInt(p, position);
    *p++ = '/';
    p = fmtInt(p, count);
    *p = 0;
    text35(4, 2, buf, C_GOLD);

    uint8_t solvedCount = 0;
    for (uint8_t i = 0; i < count; ++i) {
        const uint8_t slot = ui::groupSlot(g, i);
        if (slot != 0xFF && progress::solved(prog, slot)) solvedCount++;
    }
    p = buf;
    p = fmtStr(p, "DONE ");
    p = fmtInt(p, solvedCount);
    *p++ = '/';
    p = fmtInt(p, count);
    *p = 0;
    text35(124 - text35Width(buf), 2, buf, C_WHITE);
    gfx_hline(0, 10, 128, C_STONE);

    const uint8_t cols = count > 12 ? 6 : 4;
    const uint8_t rows =
        static_cast<uint8_t>((count + cols - 1) / cols);
    const int cellW = cols == 6 ? 18 : 24;
    const int cellH = 14;
    const int gap = 2;
    const int gridW = cols * cellW + (cols - 1) * gap;
    const int gx = (128 - gridW) / 2;
    const int gy = 14;

    const int firstRow = ui::selectorFirstRow(selectedIndex, cols);
    for (uint8_t row = 0; row < 6 && row + firstRow < rows; ++row) {
        for (uint8_t col = 0; col < cols; ++col) {
            const uint8_t idx =
                static_cast<uint8_t>((row + firstRow) * cols + col);
            if (idx >= count) continue;
            const uint8_t slot = ui::groupSlot(g, idx);
            if (slot == 0xFF) continue;
            const int x = gx + static_cast<int>(col) * (cellW + gap);
            const int y = gy + static_cast<int>(row) * (cellH + gap);
            const bool selected = slot == uiState.selectedSlot;
            const bool done = progress::solved(prog, slot);
            gfx_fillRect(x, y, cellW, cellH,
                         selected ? C_TUNNEL_LT : C_TUNNEL);
            const uint8_t edge =
                selected ? C_GOLD : (done ? C_EMERALD : C_STONE);
            gfx_rect(x, y, cellW, cellH, edge);
            if (selected) {
                gfx_rect(x + 1, y + 1, cellW - 2, cellH - 2, C_GOLD);
            }
            p = buf;
            p = fmtInt(p, static_cast<uint16_t>(idx + 1));
            *p = 0;
            const int ty = y + 3;
            text35(x + (cellW - text35Width(buf)) / 2, ty, buf,
                   selected ? C_GOLD : C_WHITE);
            if (done) {
                gfx_fillRect(x + 3, y + cellH - 4, cellW - 6, 2,
                             C_EMERALD);
            }
        }
    }

    if (const char *prompt = ui::lessonPrompt(uiState.selectedSlot))
        text35(4, 94, prompt, C_WHITE);
    text35(4, 112, "A PLAY  B MENU", C_WHITE);
    text35(4, 120, "D-PAD MOVE", C_GOLD);
    p = fmtStr(buf, "LEVEL ");
    *fmtInt(p, uiState.selectedSlot + 1) = 0;
    text35(124 - text35Width(buf), 120, buf, C_GOLD);

}

// The opening shares one palette and a burst of light behind both logos.
namespace opening {
constexpr uint16_t palette[16] = {
    0x102, 0xfff, 0x114, 0x226, 0x43a, 0x65e, 0x98f, 0xbdf,
    0x914, 0xf62, 0xff9, 0xfd2, 0x27f, 0xf45, 0x4ef, 0xd4f
};
enum : uint8_t {
    Ink, Snow, Night, Indigo, Violet, Iris, Lilac, Ice,
    Rust, Orange, Lemon, Gold, Blue, Rose, Cyan, Pink
};

inline void sparkle(int x, int y, int r, uint8_t color) {
    gfx_vline(x, y-r, 2*r+1, color);
    gfx_hline(x-r, y, 2*r+1, color);
    if (r >= 3) gfx_fillRect(x-1, y-1, 3, 3, color);
    gfx_pixel(x, y, Snow);
}

inline void burst(int cy, int height, uint8_t frame) {
    // Use horizontal spans so the display driver fills packed pixels in pairs.
    gfx_fillRect(0, 0, 128, height, Night);
    for (int y = 0; y < height; ++y) {
        const int d = y < cy ? cy-y : y-cy;
        auto rays = [y](int start, int end, uint8_t color) {
            if (start >= 64) return;
            if (end > 64) end = 64;
            gfx_hline(64+start, y, end-start, color);
            gfx_hline(64-end, y, end-start, color);
        };
        rays(d/2, d*2/3, Indigo);
        rays(d, d*3/2, Violet);
        rays(d*2, d*3, Indigo);
        rays(d*8, 64, Violet);
    }
    // Stagger the glints so they never all flash at once.
    static constexpr int8_t stars[][2] = {
        {8,-5},{21,10},{30,-14},{15,-19},{94,14},{102,-10},{118,5},{111,-18}
    };
    int phase = frame;
    for (auto &star : stars) {
        int t = (phase >> 2) & 15;
        sparkle(star[0], cy+star[1], (t < 8 ? t : 15-t)/2, phase & 16 ? Cyan : Gold);
        phase += 23;
    }
}
} // namespace opening

inline void drawSplash(uint8_t frame, bool complete = false) {
    using namespace opening;
    burst(46, 82, frame);
    // Orthographic spin of the original artwork. Pause face-on for the gold sweep.
    static constexpr int8_t cosine[] = {
        32,31,30,27,23,18,12,6,0,-6,-12,-18,-23,-27,-30,-31,
        -32,-31,-30,-27,-23,-18,-12,-6,0,6,12,18,23,27,30,31
    };
    const int t = frame & 127;
    const int angle = t < 32 ? 0 : (t-32)/3;
    const int scale = cosine[angle];
    const int sine = cosine[(angle+24)&31];
    for (int y = 0; y < 64; ++y) {
        const int depth = (scale < 0 ? -sine : sine)*(y > 48 ? 3 : 5)/32;
        const int width = abs(depth);
        // A diagonal highlight cuts across the blue facets on the rim.
        const int facet = abs((y & 15)-8);
        if (width) {
            int edge = -1;
            for (int i = 0; i < 64; ++i) {
                if (!(SNAILWARE[y*8 + i/8] & (128 >> (i&7)))) continue;
                const int x = 64 + (((i-32)*scale) >> 5);
                if (edge < 0 || (depth > 0 ? x < edge : x > edge)) edge = x;
                gfx_hline(x-width, 15+y, 2*width+1, Indigo);
            }
            if (edge >= 0) {
                gfx_hline(edge-width, 15+y, 2*width, Blue);
                gfx_hline(edge-width + facet*width/5, 15+y, 2, Cyan);
            }
        }
        for (int i = 0; i < 64; ++i) {
            if (!(SNAILWARE[y*8 + i/8] & (128 >> (i&7)))) continue;
            const int x = 64 + (((i-32)*scale) >> 5) + depth;
            const int dx = x + y/2 - 26 - t*3;
            const uint8_t face = complete ? Gold : (y > 48 ? Cyan : Snow);
            gfx_pixel(x, 15+y, dx >= 0 && dx < 9 ? (complete ? Lemon : Gold) : face);
        }
    }
    text35x2s((128 - text35x2Width("SNAILWARE")) / 2, 88, "SNAILWARE", Gold, Rust);
    const char *prompt = "PRESS ANY BUTTON";
    text35((128 - text35Width(prompt)) / 2, 116, prompt, Ice);
}


// Six-bit rows for the slanted COREWARD lettering. Draw top to bottom
// so each gold face covers the orange bevel of the preceding rows.
inline void drawWordmark() {
    using namespace opening;
    for (int y = 0; y < 14; ++y) {
        const int left = 4 + (13-y)/4;
        const uint8_t face = y < 2 ? Snow : y < 6 ? Lemon : Gold;
        for (int i = 0; i < 8; ++i) {
            const int bits = wordmarkRows[i][y/2];
            for (int col = 0; col < 6; ) {
                const int start = col++;
                if (!(bits & (32 >> start))) continue;
                while (bits & (32 >> col)) ++col;
                const int x = left + i*15 + start*2;
                const int w = (col-start)*2;
                gfx_hline(x-1, 37+y, w+1, Rust);
                gfx_hline(x, 35+y, w, Orange);
                // Sweep a narrow specular highlight over the extruded letters.
                const int shine = (chgame.frameCount & 127) * 2 - y/2;
                gfx_hline(x, 33+y, w, face);
                if (shine >= x && shine < x+w) gfx_pixel(shine, 33+y, Snow);
            }
        }
    }
}

inline uint8_t groupDone(const progress::Data &prog, uint8_t group) {
    uint8_t done = 0;
    const uint8_t count = ui::groupCount(group);
    for (uint8_t i = 0; i < count; ++i) {
        const uint8_t slot = ui::groupSlot(group, i);
        if (slot != 0xFF && progress::solved(prog, slot)) ++done;
    }
    return done;
}

// The rig is symmetric. Mirror the return arc of the turntable so only
// nine views need storage. The packed runs can cross scanlines.
inline void drawMenuRig(uint32_t frame) {
    const unsigned angle = (frame / 6) & 15;
    const bool mirror = angle > 8;
    const uint8_t *src = driller::runs + driller::offsets[mirror ? 16-angle : angle];
    int x = 0, y = 4;
    while (y < 32) {
        const uint8_t run = *src++;
        const uint8_t color = run & 15;
        for (int i = run >> 4; i >= 0; --i) {
            if (color != 15) gfx_fillRect(44+2*(mirror ? 19-x : x), y, 2, 2, color);
            if (++x == 20) { x = 0; y += 2; }
        }
    }
}

inline void drawMenu(const ui::State &s, const progress::Data &prog, bool muted,
                     bool shuffle) {
    using namespace opening;
    burst(23, 42, chgame.frameCount);
    drawMenuRig(chgame.frameCount);
    drawWordmark();
    for (uint8_t i = 0; i < ui::MENU_COUNT; ++i) {
        const bool setting = i >= ui::MENU_MUSIC;
        const int y = setting ? 101 + (i - ui::MENU_MUSIC) * 9 : 53 + i * 12;
        const int rowHeight = setting ? 8 : 11;
        const bool selected = s.menuChoice == i;
        const int left = selected ? 4 : 8;
        const uint8_t ink = selected ? Ink : Snow;
        for (int row = 0; row < rowHeight; ++row) {
            const int inset = left + (rowHeight - 1 - row) / 4;
            gfx_hline(inset, y+row, 125-2*left,
                      selected ? (row == 0 ? Lemon : row + 1 == rowHeight ? Orange : Gold)
                               : (row == 0 ? Violet : Indigo));
        }
        if (selected) {
            const int points = setting ? 3 : 4;
            for (int j = 0; j < points; ++j)
                gfx_vline(11+j, y+1+j, (setting ? 6 : 8)-2*j, Ink);
        }
        if (setting) {
            text35(20, y+2, i == ui::MENU_MUSIC ? "MUSIC" : "SHUFFLE", ink);
        } else if (i == ui::GROUP_SUPER) {
            text35(19, y+3, "SUPER", ink);
            text35x2(41, y, "EXPERT", ink);
        } else {
            text35x2(20, y, ui::groupTitle(i), ink);
        }
        char count[12];
        const char *value = i == ui::MENU_MUSIC ? (muted ? "OFF" : "ON") :
                            i == ui::MENU_SHUFFLE ? (shuffle ? "ON" : "OFF") : "";
        if (i < ui::GROUP_COUNT) {
            char *p = fmtInt(count, groupDone(prog, i)); *p++ = '/';
            *fmtInt(p, ui::groupCount(i)) = 0;
            value = count;
        }
        text35(116-text35Width(value), y + (setting ? 2 : 3), value,
               selected ? Ink : Cyan);
    }
    const char *footer = s.canResume ? "A SELECT  B RESUME" : "A SELECT";
    text35((128 - text35Width(footer)) / 2 - (s.unsaved ? 6 : 0), 120, footer, Ice);
}

struct View {
    int scale;
    int ox, oy;              // screen pixel of cell (0,0); negative when scrolled
    int areaX, areaY;        // visible board viewport rect
    int areaW, areaH;
    uint16_t camCol, camRow;
    uint16_t visCols, visRows;
};

inline int clampInt(int v, int lo, int hi) {
    return v < lo ? lo : (v > hi ? hi : v);
}

inline View closeView(const game::State &s) {
    View v;
    v.scale = TILE;
    v.areaX = CLOSE_X;
    v.areaY = CLOSE_Y;
    v.areaW = VIEW_W * TILE;
    v.areaH = VIEW_H * TILE;
    if (s.width <= VIEW_W) {
        v.camCol = 0;
        v.visCols = s.width;
        v.ox = CLOSE_X;
    } else {
        v.visCols = VIEW_W;
        int cam = static_cast<int>(s.pos % s.width) - 4;
        cam = clampInt(cam, 0, static_cast<int>(s.width) - VIEW_W);
        v.camCol = static_cast<uint16_t>(cam);
        v.ox = CLOSE_X - cam * TILE;
    }
    if (s.height <= VIEW_H) {
        v.camRow = 0;
        v.visRows = s.height;
        v.oy = CLOSE_Y;
    } else {
        v.visRows = VIEW_H;
        int cam = static_cast<int>(s.pos / s.width) - 3;
        cam = clampInt(cam, 0, static_cast<int>(s.height) - VIEW_H);
        v.camRow = static_cast<uint16_t>(cam);
        v.oy = CLOSE_Y - cam * TILE;
    }
    return v;
}

inline int overviewScale(const game::State &s) {
    if (overviewFits(s)) {
        int fit = 124 / static_cast<int>(s.width);
        const int sy = 104 / static_cast<int>(s.height);
        if (sy < fit) fit = sy;
        return fit > 13 ? 13 : fit;
    }
    int sc = TILE;
    const int sx = 128 / static_cast<int>(s.width);
    const int sy = OV_H / static_cast<int>(s.height);
    if (sx < sc)
        sc = sx;
    if (sy < sc)
        sc = sy;
    if (sc < MIN_SCALE)
        sc = MIN_SCALE;
    return sc;
}

inline View overviewView(const game::State &s) {
    const bool fits = overviewFits(s);
    View v;
    v.scale = overviewScale(s);
    v.areaX = 0;
    if constexpr (levels::BUILTIN_ONLY) {
        const int bw = static_cast<int>(s.width) * v.scale;
        const int bh = static_cast<int>(s.height) * v.scale;
        v.areaY = 12;
        v.areaW = 128;
        v.areaH = 104;
        v.camCol = v.camRow = 0;
        v.visCols = s.width;
        v.visRows = s.height;
        v.ox = (128 - bw) / 2;
        v.oy = 12 + (104 - bh) / 2;
        return v;
    }
    v.areaY = fits ? 12 : OV_Y;
    v.areaW = 128;
    v.areaH = fits ? 104 : OV_H;
    const int sc = v.scale;
    const int bw = static_cast<int>(s.width) * sc;
    const int bh = static_cast<int>(s.height) * sc;
    if (bw <= (fits ? 124 : 128)) {
        v.camCol = 0;
        v.visCols = s.width;
        v.ox = (128 - bw) / 2;
    } else {
        v.visCols = static_cast<uint16_t>(128 / sc);
        int cam = static_cast<int>(s.pos % s.width) - v.visCols / 2;
        cam = clampInt(cam, 0, static_cast<int>(s.width) - v.visCols);
        v.camCol = static_cast<uint16_t>(cam);
        v.ox = -cam * sc;
    }
    if (bh <= (fits ? 104 : OV_H)) {
        v.camRow = 0;
        v.visRows = s.height;
        v.oy = fits ? 12 + (104 - bh) / 2 : OV_Y + (OV_H - bh) / 2;
    } else {
        v.visRows = static_cast<uint16_t>(OV_H / sc);
        int cam = static_cast<int>(s.pos / s.width) - v.visRows / 2;
        cam = clampInt(cam, 0, static_cast<int>(s.height) - v.visRows);
        v.camRow = static_cast<uint16_t>(cam);
        v.oy = OV_Y - cam * sc;
    }
    return v;
}

inline bool cellVisible(const View &v, int col, int row) {
    return col >= static_cast<int>(v.camCol) &&
           col < static_cast<int>(v.camCol + v.visCols) &&
           row >= static_cast<int>(v.camRow) &&
           row < static_cast<int>(v.camRow + v.visRows);
}

inline void drawOffscreenMarker(const View &v, int col, int row, int sc,
                                uint8_t color = 14) {
    const int cx = v.ox + col * sc + sc / 2;
    const int cy = v.oy + row * sc + sc / 2;
    const int x0 = v.areaX;
    const int y0 = v.areaY;
    const int x1 = v.areaX + v.areaW;
    const int y1 = v.areaY + v.areaH;
    const bool left = col < static_cast<int>(v.camCol);
    const bool right = col >= static_cast<int>(v.camCol + v.visCols);
    const bool top = row < static_cast<int>(v.camRow);
    const bool bottom = row >= static_cast<int>(v.camRow + v.visRows);
    if (left || right) {
        int my = clampInt(cy, y0 + 1, y1 - 4);
        const int mx = left ? x0 : x1 - 2;
        gfx_fillRect(mx, my, 2, 3, color);
    }
    if (top || bottom) {
        int mx = clampInt(cx, x0 + 1, x1 - 4);
        const int my = top ? y0 : y1 - 2;
        gfx_fillRect(mx, my, 3, 2, color);
    }
}

inline uint8_t lastCutTile = levels::DIRT;

inline void drawBoardView(const game::State &s, uint8_t cutFlash, const View &v,
                          bool webArt, uint8_t portalFlash, uint8_t rejectFlash,
                          uint8_t undoFlash) {
    static uint8_t tick = 0;
    tick = static_cast<uint8_t>((tick + 1) % 160);
    const int sc = v.scale;
    const bool exitOpen = s.gemsLeft == 0;
    const uint16_t colEnd =
        (v.camCol + v.visCols < s.width) ? v.camCol + v.visCols : s.width;
    const uint16_t rowEnd =
        (v.camRow + v.visRows < s.height) ? v.camRow + v.visRows : s.height;

    // Visible board tiles only.
    for (uint16_t row = v.camRow; row < rowEnd; ++row) {
        for (uint16_t col = v.camCol; col < colEnd; ++col) {
            const uint16_t cell = static_cast<uint16_t>(row * s.width + col);
            const int x = v.ox + static_cast<int>(col) * sc;
            const int y = v.oy + static_cast<int>(row) * sc;
            if (webArt) {
                drawTile(x, y, s.board[cell], exitOpen, cell, tick);
            } else {
                drawTile(x, y, s.board[cell], exitOpen, cell, 160, sc);
            }
        }
    }

    // Target/aim cue around the next cell when it is visible.
    const game::Target t = game::target(s);
    bool boring = false;
    uint16_t boreDest = game::INVALID_CELL;
    game::Dir boreDir = game::UP;
    if (webArt && cutFlash > 0 && s.cutCount > 0) {
        const uint16_t entry = s.cuts[s.cutCount - 1];
        boreDir = static_cast<game::Dir>(entry & 3u);
        boreDest = game::nextCell(static_cast<uint16_t>(entry >> 2), boreDir, s.width,
                                  s.height);
        boring =
            boreDest != game::INVALID_CELL && boreDest == s.pos && boreDir == s.aim;
    }
    if (!boring && t.cell != game::INVALID_CELL && t.cell < s.cells) {
        const int col = static_cast<int>(t.cell % s.width);
        const int row = static_cast<int>(t.cell / s.width);
        if (cellVisible(v, col, row)) {
            const int tx = v.ox + col * sc;
            const int ty = v.oy + row * sc;
            const uint8_t cue =
                (t.tile == levels::BEDROCK || t.cost > s.energy) ? 7 : 14;
            if (webArt)
                corners(tx, ty, 13, 3, cue);
            else
                corners(tx, ty, sc, sc == TILE ? 2 : 1, cue);
        }
    }

    // Crystal previews match the browser; ordinary terrain has no preview footprint.
    for (uint16_t i = 0; i < s.previewCount; ++i) {
        if (webArt && !game::isGem(t.tile))
            break;
        const uint16_t cell = static_cast<uint16_t>(s.queue[i] >> 3);
        if (cell >= s.cells)
            continue;
        const uint8_t cost = game::tileCost(s.board[cell]);
        if (cost == 0 || cost == 0xFF)
            continue;
        const int col = static_cast<int>(cell % s.width);
        const int row = static_cast<int>(cell / s.width);
        if (cellVisible(v, col, row)) {
            const int px = v.ox + col * sc;
            const int py = v.oy + row * sc;
            const uint8_t phase = (tick / 2 + 12 - (i * 2) % 12) % 12;
            if (webArt) {
                corners(px + 1, py + 1, 11, 3, phase < 6 ? 14 : 6);
            } else if (phase < 6) {
                corners(px, py, sc, sc == TILE ? 2 : 1, 14);
            } else {
                corners(px, py, sc, sc == TILE ? 2 : 1, 6);
            }
            if (undoFlash && game::isGem(s.board[cell]) && ((tick + i) & 1u) == 0) {
                const int gx = px + sc / 2, gy = py + sc / 2;
                gfx_pixel(gx, gy - 1, 15);
                gfx_pixel(gx - 1, gy, 15);
                gfx_pixel(gx + 1, gy, 15);
                gfx_pixel(gx, gy + 1, 15);
            }
        } else {
            drawOffscreenMarker(v, col, row, sc);
        }
    }

    if (exitOpen) {
        for (uint16_t cell = 0; cell < s.cells; ++cell) {
            if (s.board[cell] != levels::EXIT) continue;
            const int col = cell % s.width, row = cell / s.width;
            if (cellVisible(v, col, row)) {
                if (portalFlash) {
                    const int cx = v.ox + col * sc + sc / 2;
                    const int cy = v.oy + row * sc + sc / 2;
                    const int radius = 1 + (16 - portalFlash) / 4;
                    gfx_hline(cx - radius, cy, 2 * radius + 1, 15);
                    gfx_vline(cx, cy - radius, 2 * radius + 1, 15);
                    gfx_pixel(cx - radius, cy, 5);
                    gfx_pixel(cx + radius, cy, 5);
                    gfx_pixel(cx, cy - radius, 5);
                    gfx_pixel(cx, cy + radius, 5);
                }
            } else {
                drawOffscreenMarker(v, col, row, sc, 5);
            }
            break;
        }
    }

    if (webArt && boring) {
        const uint16_t dest = boreDest;
        const game::Dir dir = boreDir;
        if (cellVisible(v, dest % s.width, dest / s.width)) {
            const int x = v.ox + (dest % s.width) * sc;
            const int y = v.oy + (dest / s.width) * sc;
            drawTile(x, y, lastCutTile, false, dest, tick);
            const int remaining = (cutFlash * 12 + 5) / 10;
            const int depth = 12 - remaining;
            if (dir == game::RIGHT)
                gfx_fillRect(x, y, depth, sc, 0);
            else if (dir == game::LEFT)
                gfx_fillRect(x + sc - depth, y, depth, sc, 0);
            else if (dir == game::DOWN)
                gfx_fillRect(x, y, sc, depth, 0);
            else
                gfx_fillRect(x, y + sc - depth, sc, depth, 0);
        }
    } else if (!webArt && cutFlash > 0 && s.cutCount > 0) {
        const uint16_t entry = s.cuts[s.cutCount - 1];
        const uint16_t origin = static_cast<uint16_t>(entry >> 2);
        const game::Dir dir = static_cast<game::Dir>(entry & 3u);
        const uint16_t targetCell = game::nextCell(origin, dir, s.width, s.height);
        if (targetCell != game::INVALID_CELL &&
            cellVisible(v, targetCell % s.width, targetCell / s.width)) {
            const int fx = v.ox + (targetCell % s.width) * sc,
                      fy = v.oy + (targetCell / s.width) * sc;
            gfx_rect(fx + 1, fy + 1, sc - 2, sc - 2, C_WHITE);
        }
    }

    // Rig and aim pointer (camera always keeps the rig visible).
    const int rcol = static_cast<int>(s.pos % s.width);
    const int rrow = static_cast<int>(s.pos / s.width);
    if (cellVisible(v, rcol, rrow)) {
        const int rx = v.ox + rcol * sc;
        const int ry = v.oy + rrow * sc;
        if (webArt) {
            int shiftX = 0;
            int shiftY = 0;
            if (boring) {
                const int remaining = (cutFlash * 12 + 5) / 10;
                shiftX = boreDir == game::RIGHT  ? -remaining
                         : boreDir == game::LEFT ? remaining
                                                 : 0;
                shiftY = boreDir == game::DOWN ? -remaining
                         : boreDir == game::UP ? remaining
                                               : 0;
            }
            if (rejectFlash) shiftX += (rejectFlash & 2u) ? 1 : -1;
            const uint8_t idleSpin = tick % 96;
            const uint8_t bitPhase = cutFlash ? tick >> 1
                                               : idleSpin < 8 ? idleSpin >> 1 : 0;
            drawRig(rx + shiftX, ry + shiftY, s.aim, bitPhase);
        } else {
            drawRigSmall(rx + (rejectFlash ? ((rejectFlash & 2u) ? 1 : -1) : 0),
                         ry, sc, s.aim);
        }
    }

    if (cutFlash && s.cutCount && game::isGem(lastCutTile)) {
        const uint16_t entry = s.cuts[s.cutCount - 1];
        const uint16_t cell = game::nextCell(static_cast<uint16_t>(entry >> 2),
                                             static_cast<game::Dir>(entry & 3u),
                                             s.width, s.height);
        if (cell != game::INVALID_CELL && cellVisible(v, cell % s.width, cell / s.width)) {
            const int cx = v.ox + (cell % s.width) * sc + sc / 2;
            const int cy = v.oy + (cell / s.width) * sc + sc / 2;
            const int age = 10 - cutFlash;
            const int d = 3 + age / 2;
            const uint8_t color = tilePalette[lastCutTile][2];
            for (int n = 0; n < 4; ++n)
                gfx_pixel(cx + ((n & 1) ? d : -d), cy + ((n & 2) ? d : -d), color);
        }
    }
}

} // namespace render_detail

inline void drawScreen(const game::State &s, uint8_t cutFlash, bool overview,
                       const ui::State &uiState, const progress::Data &prog,
                       const char *song, bool muted, uint8_t portalFlash = 0,
                       const uint8_t *levels = nullptr, uint8_t solveAge = 10,
                       bool shuffle = true, uint8_t rejectFlash = 0,
                       uint8_t undoFlash = 0, bool perfectWin = false) {
    using namespace render_detail;
    gfx_clear(C_VOID);

    if (uiState.screen == ui::SPLASH) {
        drawSplash(chgame.frameCount, ui::allComplete(prog));
        return;
    }
    if (uiState.screen == ui::MENU) {
        drawMenu(uiState, prog, muted, shuffle);
        drawUnsavedIndicator(uiState);
        return;
    }

    if (uiState.screen == ui::SELECTOR) {
        drawSelectorScreen(uiState, prog);
        drawUnsavedIndicator(uiState);
        return;
    }

    if (overview) {
        drawHudOverview(s);
    } else {
        // Top HUD and separators (close-view layout).
        drawHud(s, chgame.frameCount);
        gfx_hline(0, 11, 128, 2);
    }

    if (s.width == 0 || s.height == 0 || s.cells == 0)
        return;

    const View v = overview ? overviewView(s) : closeView(s);
    drawBoardView(s, cutFlash, v, !overview, portalFlash, rejectFlash, undoFlash);
    if (!overview && s.height < VIEW_H && uiState.screen == ui::PLAY && !s.won) {
        if (const char *prompt = ui::lessonPrompt(uiState.currentSlot)) {
            text35(4, 101, prompt, 14);
            if (uiState.currentSlot < 4) {
                text35(4, 74, "SOLVE  GEMS THEN EXIT", 14);
                text35(4, 83, "PERFECT  SPEND 2", 11);
            }
        }
    }
    if (uiState.screen == ui::PLAY && s.won) {
        drawWinOverlay(uiState, prog, solveAge, perfectWin, true);
    } else if (uiState.screen == ui::PAUSE) {
        const uint8_t silent[4] = {};
        drawPauseOverlay(uiState, song, muted, levels ? levels : silent);
    }
    drawUnsavedIndicator(uiState,
                         uiState.screen == ui::PLAY || uiState.screen == ui::PAUSE);
}
