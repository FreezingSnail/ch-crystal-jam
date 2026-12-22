// Experiment only. Include inside namespace levels in an isolated sketch.
// The benchmark uses one mode bit, three shape bits and four energy bits.
namespace probe {
struct Reader {
    const uint8_t *data;
    unsigned remaining, buffer = 0, bits = 0;
    bool error = false;
    unsigned read(unsigned n) {
        if (bits < n) {
            if (!remaining) { error = true; return 0; }
            --remaining;
            buffer = (buffer << 8) | *data++;
            bits += 8;
        }
        bits -= n;
        return (buffer >> bits) & ((1u << n) - 1);
    }
};
constexpr uint8_t shapes[][2] = {{9,8},{10,8},{10,9},{11,9},{12,9},{13,10}};
constexpr uint8_t other[] = {2,5,6,7,4,8,0,1,11,12,13,3};
}

inline bool decode(const uint8_t* pack, uint16_t size, uint16_t count,
                   uint16_t slot, uint8_t* board, uint16_t capacity, Info& info) {
    info = {};
    if (!pack || !board || slot >= count) return false;
    // No offset table. Walk bounded record lengths only, skipping tile data.
    unsigned pos = 0;
    for (unsigned i=0; i<slot; ++i) {
        if (pos >= size) return false;
        pos += 2u + pack[pos];
    }
    if (pos+2 > size || pos+2+pack[pos] > size) return false;
    unsigned header = pack[pos+1], shape = (header >> 4) & 7;
    if (shape >= 6 || !(header & 15)) return false;
    unsigned w = probe::shapes[shape][0], h = probe::shapes[shape][1];
    if (w*h > capacity) return false;
    probe::Reader reader{pack+pos+2, pack[pos]};
    unsigned starts=0, exits=0, gems=0;
    for (unsigned i=0; i<w*h; ++i) {
        unsigned tile;
#if PROBE_BITMAP
        if (header & 128) {
            if (!reader.read(1)) tile = reader.read(1) ? STONE : BASALT;
            else {
                unsigned code = reader.read(4);
                if (code>=12) return false;
                tile = probe::other[code];
            }
        } else
#endif
        if (!reader.read(1)) tile = BASALT;
        else if (!reader.read(1)) tile = STONE;
        else {
#if PROBE_SHORT
            unsigned code = reader.read(3);
            if (code>=4) code = 4 + 2*(code-4) + reader.read(1);
#else
            unsigned code = reader.read(4);
            if (code>=12) return false;
#endif
            tile = probe::other[code];
        }
#if PROBE_SWAP
        if ((header & 128) && (tile==STONE || tile==BASALT)) tile ^= STONE ^ BASALT;
#endif
        if (tile==START) { ++starts; info.start=i; tile=TUNNEL; }
        else if (tile==EXIT) ++exits;
        else if ((tile>=SAPPHIRE && tile<=AMETHYST) || tile>=11) ++gems;
        board[i]=tile;
    }
    info.width=w; info.height=h; info.cells=w*h; info.energy=header & 15;
    return !reader.error && !reader.remaining && !(reader.buffer & ((1u<<reader.bits)-1))
        && starts==1 && exits==1 && gems;
}
