"""Compose Story motifs and drilling tracks as native ATMlib2 full scores."""
import sys
from itertools import groupby
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
TRACES = (ROOT / "tst/coreward_traces.txt").read_text().splitlines()


def story(number):
    i = next(i for i, line in enumerate(TRACES) if line.startswith(f"LEVEL {number-1} "))
    width = int(TRACES[i].split()[2])
    cells = TRACES[i+1].split()[1]
    return [cells[k:k+width] for k in range(0, len(cells), width)]


# Commands in src/vendor/AtmFx/atmfx/atm_cmd_constants.h. Pitches use MIDI
# numbers here, then C2 becomes tracker note 1. Bars use 16 grid positions.
END, TEMPO, VOL, MOD, CUE, LOOP, CALL, DELAY, REPEAT = 97, 114, 116, 118, 119, 128, 130, 133, 146


def wait(t):
    assert 0 <= t <= 256
    return [] if not t else [63+t] if t <= 32 else [DELAY, t-1]


def bar(events, swing=False):
    """Each event gives step, pitch, volume, gate in ticks, optional decay."""
    def time(step):
        return step*6 + (2 if swing and step % 2 else 0)

    out = []
    cursor = 0
    for step, pitch, volume, gate, *tail in sorted(events):
        assert 36 <= pitch <= 98 and 0 < volume <= 127
        out += wait(time(step)-cursor) + [pitch-35, VOL, volume]
        if tail:
            out += wait(2) + [VOL, tail[0]] + wait(gate-2)
        else:
            out += wait(gate)
        out += [0]
        cursor = time(step)+gate
    return tuple(out + wait(96-cursor) + [END])


def kick(steps, swing=False):
    out = []
    cursor = 0
    for step in steps:
        start = step*6 + (2 if swing and step % 2 else 0)
        out += wait(start-cursor) + [32, VOL, 56, 64, 10, 65, 1, VOL, 35, 64, 0]
        cursor = start+4
    return tuple(out + wait(96-cursor) + [END])


def kit(grid, swing=False):
    # Noise kit: strong backbeat, softer ghost snare, open and closed hats.
    hits = {'S': (56, 6, 22), 'g': (22, 3, 8), 'o': (20, 5, 9), 'x': (14, 2, 0)}
    assert len(grid) == 16
    return bar([(s, 60, *hits[c]) for s, c in enumerate(grid) if c != '.'], swing)


def score(name, tempo, mods, parts):
    # Reuse identical bars across the entire arrangement, including rests.
    bars = len(parts[0][1].replace(' ', ''))
    assert bars in (16, 24, 32) and len(parts) == 4
    patterns = [None]*4
    for ch, (bank, form) in enumerate(parts):
        seq = [LOOP, ch, MOD, mods[ch]]
        if ch == 0:
            seq += [TEMPO, tempo]
        form = form.replace(' ', '')
        assert len(form) == bars
        for key, group in groupby(form):
            phrase = bank[int(key)]
            if phrase not in patterns:
                patterns.append(phrase)
            index, n = patterns.index(phrase), len(list(group))
            seq += [CALL, index] if n == 1 else [REPEAT, index, n-1]
        patterns[ch] = seq + ([CUE, 1] if not ch else []) + [END]
    data = [3, len(patterns)]
    offset = 7 + 2*len(patterns)
    for pattern in patterns:
        data += [offset & 255, offset >> 8]
        offset += len(pattern)
    data += [4, 0, 1, 2, 3]
    for pattern in patterns:
        data.extend(pattern)
    out = [f"constexpr uint32_t {name}Ticks = {bars*96*(2000//tempo)};",
           f"static const uint8_t {name}[] = {{"]
    for i in range(0, len(data), 16):
        out.append("    " + ", ".join(map(str, data[i:i+16])) + ",")
    return "\n".join(out + ["};", ""])


rest = bar([])


def cascade():
    # Follow the connected sapphires from the first cut in Story 2. Each step
    # climbs the G minor pentatonic. The opening spreads the six-note climb
    # over two bars and answers with its descending reply, over the full
    # breakbeat from bar one.
    board = story(2)
    y = next(i for i, row in enumerate(board) if '@' in row)
    x = board[y].index('@')
    chain = [(x, y-1)]
    for a, b in chain:
        for p, q in ((a,b-1), (a,b+1), (a-1,b), (a+1,b)):
            if board[q][p] == 's' and (p,q) not in chain:
                chain.append((p,q))
    assert len(chain) == 6
    tune = [[67,70,72,74,77,79][a-x+y-1-b] for a,b in chain]
    g4, bb4, c5, d5, f5, g5 = tune
    # A: two-bar climb (G/Bb/C then D/F/G), two-bar descending reply over
    # Gm-Bb-F-Eb, so every landing note sits on a chord tone or added sixth.
    climb1 = bar([(0, g4, 29, 14, 11), (4, bb4, 26, 10, 9), (8, c5, 26, 18, 10)])
    climb2 = bar([(0, d5, 29, 14, 11), (4, f5, 26, 10, 9), (8, g5, 27, 22, 10)])
    reply1 = bar([(0, g5, 27, 10, 10), (3, f5, 25, 8, 9), (6, d5, 25, 16, 9)])
    reply2 = bar([(0, c5, 26, 8, 9), (3, bb4, 24, 8, 9), (6, g4, 26, 18, 8)])
    # B: flowing eighth-note variation over Gm-Bb-Gm-F / Gm-Bb-F-Bb.
    bgm = bar([(0, g4, 27, 8, 10), (3, bb4, 24, 6, 9), (6, d5, 25, 8, 9),
               (8, c5, 23, 6, 8), (10, bb4, 24, 8, 9), (13, g4, 26, 14, 8)])
    bbb = bar([(0, bb4, 27, 8, 10), (3, d5, 24, 6, 9), (6, f5, 25, 8, 9),
               (8, g5, 23, 6, 8), (10, f5, 24, 8, 9), (13, d5, 26, 14, 8)])
    bgm2 = bar([(0, d5, 27, 8, 10), (3, f5, 24, 6, 9), (6, g5, 25, 8, 9),
                (8, f5, 23, 6, 8), (10, d5, 24, 8, 9), (13, bb4, 26, 14, 8)])
    bf = bar([(0, c5, 27, 8, 10), (3, f5, 24, 6, 9), (6, g5, 25, 8, 9),
              (8, f5, 23, 6, 8), (10, c5, 24, 8, 9), (13, g4, 26, 14, 8)])
    bbb2 = bar([(0, c5, 27, 8, 10), (3, d5, 24, 6, 9), (6, f5, 25, 8, 9),
                (8, g5, 26, 8, 10), (10, f5, 24, 8, 9), (13, d5, 26, 14, 8)])
    lead = [climb1, climb2, reply1, reply2, bgm, bbb, bgm2, bf, bbb2]
    bass = [bar([(0,n,48,19,36),(5,n+7,38,8),(7,n+12,39,15,23),
                 (11,n,44,16),(15,n+7,27,4)]) for n in (43,39,46,41)]
    # Strip the ascent back to two low echoes, then bring the reply forward
    # over the returning breakbeat before the last full climb.
    lead += [bar([(0,55,25,20,12),(8,60,21,16,10)]),
             bar([(0,58,25,20,12),(8,65,21,16,10)])]
    return score('cascade', 64, [78,128,128,128], [
        (lead, '01230123 45674578 89234578 01230123'),
        (bass, '02310231 02030232 02310232 02310231'),
        ([kick(t) for t in ([0,6,10],[0,7,9,14],[0,3,10,15],[0])],
         '01010102 01010102 33310102 01010102'),
        ([kit(g) for g in ('x.x.S..gx.x.S.x.', 'xgx.S.ox.xg.S.gx', 'x.x.Sgxx.ox.SgSg', '..o...x...o...x.')],
         '01010102 11010102 33011102 01010102')])

def basalt():
    # Read the outermost and middle seams of Story 1. Harder tiles strike
    # louder and higher. Constrain the pitch material to a C minor ninth.
    board = story(1)
    def seam(y, lift):
        cells = board[y][:8] + board[y+1][:8]
        arp = []
        for i, cell in enumerate(cells):
            cost = {'d':1,'o':2,'+':3}.get(cell, 0)
            if cost:
                pitch = (0, 60, 63, 67)[cost] + lift[i % 4]
                arp.append((i,pitch,6+5*cost,2+cost))
        return bar(arp)
    arp = [seam(0,[0,7,0,7]), seam(2,[0,7,12,7]), seam(4,[0,0,7,12]),
           seam(6,[12,7,0,7]), rest]
    bass = [bar([(2,n,44,9),(5,n+12,28,5),(6,n,45,10),(10,n+7,39,9),
                 (13,n,32,5),(14,n,41,8)]) for n in (36,39,41,43)]
    return score('basalt', 52, [40,110,128,128], [
        (arp, '2201 0001 0203 3132 4412 0301'),
        (bass, '0000 0001 0021 3321 2200 0120'),
        ([kick([0,4,8,12]), kick([0,4,8,11,12,15]), rest], '0000 0001 0001 0001 2220 0001'),
        ([kit(g) for g in ('..o...o...o...o.', 'x.o.S.o.x.o.S.ox', 'xxogS.o.xxogSxox', '....g.......g...')],
         '3000 0001 1112 1212 3301 1112')])


def pivot():
    # Story 5's rightward cut into amethyst turns down toward sapphire.
    # Rotate the four-beat answer clockwise by the same quarter-turn.
    board = story(5)
    y = next(i for i, row in enumerate(board) if '@' in row)
    x = board[y].index('@')+1
    assert board[y][x] == 'a'
    distance = next(d for d in range(1,len(board)-y) if board[y+d][x] == 's')
    def hook(turns):
        motif = [(0,73),(3,76),(5,78),(8,81),(10,78),(11,76),(14,73)]
        return bar([((i+4*turns)%16, n, 26 if i%2 == 0 else 18,
                     8 if i%2 == 0 else 3, 11) for i,n in motif], True)
    lead = [hook(i) for i in range(4)] + [rest]
    bass = [bar([(0,n,43,10),(2,n+12,26,5),(3,n,38,3),(6,n+7,36,8),
                 (8,n,42,11),(11,n+12,31,3),(12,n+10,33,9),
                 (15,n+7,32,3)], True) for n in (42,47,38,40)]
    return score('pivot', 48, [54,100,128,128], [
        (lead, '4401 0123 4434 0120'),
        (bass, '0010 2233 1133 0010'),
        ([kick(t,True) for t in ([0,distance,8,10],[0,6,9,14],[0,3,7,10,15],[0,8])],
         '0001 0102 3331 0102'),
        ([kit(g,True) for g in ('x.x.S..gx.o.S.x.', 'x.ogS.x..gx.S.xx', 'x.x.Sgxx..o.Sgxg', '....S.......S...')],
         '3001 0102 3301 0102')])


# Native ATMlib2 effects. Each pair opens and closes one effect window.
# The arpeggiator and note cut share the retrigger slot.
minor = ([148, 1, 0x37], [99])
major = ([148, 1, 0x47], [99])
chop = ([132, 0x42], [99])           # three ticks on, three off
rise = ([131, 1], [98])              # climb a semitone every two ticks
fall = ([131, 0x81], [98])
vibrato = ([166, 1, 5, 4], [134, 1])
pulse = ([166, 2, 11, 5], [134, 2])
sweep = ([161, 2, 6, 1], [129, 2])   # advance duty every other tick
pluck = ([145, 0, 254], [129, 0])
roll = ([117, (38 << 2) | 1], [100])


def phrase(events, volume):
    """Write (sixteenth, MIDI pitch, gate in ticks, optional effect, accent)."""
    out, cursor = [], 0
    for step, pitch, gate, *options in events:
        start = step * 6
        on, off = options[0] if options else ([], [])
        level = options[1] if len(options) > 1 else volume
        assert 36 <= pitch <= 98 and 0 < level <= 127 and gate > 0
        out += wait(start-cursor) + [pitch-35, VOL, level] + on
        out += wait(gate) + off + [0]
        cursor = start + gate
    return tuple(out + wait(96-cursor) + [END])


def drums(kicks, grids, kick_form, kit_form, fill):
    return [([kick(steps) for steps in kicks], kick_form),
            ([kit(grid) for grid in grids] + [fill], kit_form)]


def auger():
    # E minor. The bit catches in groups of three sixteenths before breaking
    # loose into a long B. The rising pickup points back to E.
    lead = [phrase(line, 28) for line in [
        [(0,76,17,chop),(3,79,5),(5,76,8,pluck),(7,83,21,vibrato),(12,81,5),(14,79,9,pluck)],
        [(1,76,5),(3,71,10),(6,74,5),(7,76,17,chop),(11,79,8),(14,71,11,rise)],
        [(0,72,22,major),(5,76,9),(8,79,17,chop),(12,76,17,pluck)],
        [(0,74,14,major),(3,81,8),(6,78,9),(9,74,15,pluck),(13,69,15,rise)],
        [(0,64,34,minor),(10,71,18,fall)]]] + [rest]
    bass = [phrase([(0,n,11),(3,n,5),(5,n+12,6),(7,n,14,pulse),
                    (10,n+7,5),(12,n,9),(15,n+12,4)], 41) for n in (40,36,38)]
    # Trade the chopped hook for a low E pedal and a high answer in bars 17–24.
    lead.append(phrase([(0,83,16,vibrato),(4,79,5),(7,76,10),(12,74,16,fall)], 25))
    # Accelerating drill roll, saved for the two sixteen-bar turnarounds.
    fill = phrase([(0,60,2),(2,60,3),(4,60,6,roll,55),(7,60,2),
                   (9,60,4),(10,60,3),(12,60,11,roll,31),
                   (14,60,5,roll,42),(15,60,4,roll,53)], 16)
    return score('auger', 72, [76,101,128,128], [
        (lead, '0101 2301 0123 2361 4546 4641 2301 2361'),
        (bass, '0000 1200 0012 1200 0000 0000 1200 1200'),
        *drums([[0,6,10],[0,3,7,10,14],[0,10]],
               ['x.x.S.xx.gx.S.xg','x.ogS.xg.x.xSgxx','..x.S.......S...'],
               '0001 0101 0001 0101 2222 2201 0101 0001',
               '0001 0101 0101 0103 2222 2211 0101 0103', fill)])


def magma():
    # A minor hard dance. Offbeat octave bass under bright chord punches.
    # Drop to half-time for four bars, rebuild with an octave scoop.
    lead = [phrase(line, 26) for line in [
        [(0,69,15,minor),(4,76,5),(6,81,11,pluck),(9,76,5),(11,72,11),(14,69,9,minor)],
        [(0,65,16,major),(4,72,5),(6,77,10,pluck),(9,76,5),(11,72,9),(14,69,8)],
        [(0,67,15,major),(4,74,5),(6,79,19,vibrato),(10,74,6),(12,67,19,major)],
        [(2,76,11,pluck),(6,72,10,pluck),(10,69,11,pluck),(14,64,11,rise)],
        [(0,69,46,sweep),(8,57,24,rise),(12,69,22,chop)]]]
    bass = [phrase([(step,n+(12 if step%4==1 else 0),4 if step%4==1 else 10)
                    for step in (2,5,6,10,13,14)], 40) for n in (45,41,43)]
    # Let the offbeat hats ring, then a sustained snare swell and one beat of air.
    fill = phrase([(2,60,4),(4,60,5,roll,44),(6,60,4),
                   (8,60,10,roll,26),(10,60,12,roll,48)], 19)
    return score('magma', 68, [46,91,128,128], [
        (lead, '0312 0012 3312 4344 0012 0312'),
        (bass, '0012 0012 0012 0000 0012 0012'),
        *drums([[0,4,8,12],[0,4,8,11,12,15],[0,8]],
               ['..o.S.o...o.S.o.','xxoxSxox.xoxSxox','....S.......S...'],
               '0000 0001 0000 2222 0000 0001',
               '0000 1113 0101 2223 1111 0101', fill)])


def ratchet():
    # D minor electro. Short pick strikes answer a descending bent whistle.
    # Leave holes in the lead for the pulse-width bass to take the foreground.
    lead = [phrase(line, 26) for line in [
        [(0,81,13,fall),(3,74,5),(6,77,8,pluck),(9,74,4),(10,72,5),(13,69,13,vibrato)],
        [(2,62,17,chop),(6,69,5),(8,72,9),(11,74,16,pulse),(15,77,4)],
        [(0,79,12,fall),(3,74,6),(5,70,10,pluck),(9,67,17,minor),(13,74,9)],
        [(1,69,5),(3,73,4),(4,69,14,major),(8,73,10),(11,69,18,chop),(15,73,4)],
        [(0,74,40,pulse),(10,86,24,fall)]]] + [rest]
    bass = [phrase([(0,n,16,sweep),(3,n+12,4),(5,n,5),(6,n+7,8),
                    (9,n,16,chop),(12,n+12,5),(14,n,9)], 38) for n in (38,43,45)]
    # Two clipped pairs answer the bent whistle, displaced from the kick.
    fill = phrase([(0,60,2),(4,60,4,roll,51),(6,60,3),(9,60,3,roll,42),
                   (10,60,2),(13,60,3,roll,31),(14,60,3,roll,48)], 13)
    return score('ratchet', 64, [94,63,128,128], [
        (lead, '0123 0523 4545 1123 0123 1023'),
        (bass, '0012 0012 0000 0012 0012 0012'),
        *drums([[0,3,6,9,14],[0,5,8,10,15],[0,6,8]],
               ['x..xS.o..x.xS..x','xgx.S.xox.x.Sgxx','x...S...x...S...'],
               '0101 0001 2221 1010 0101 0101',
               '0001 0101 2223 1111 0101 0103', fill)])


def coreward():
    # Title music. Stretch Drift's A-C-E-D pickup over a deep D pedal.
    # The last four bars strip away the drums and answer in a lower octave.
    bell = [phrase(line, 28) for line in [
        [(0,69,10,pluck),(2,72,10,pluck),(4,76,17,pluck),(7,74,31,vibrato),
         (13,74,12,pluck,13)],
        [(1,65,10,pluck),(3,69,12,pluck),(6,72,12,pluck),(8,70,22,pulse),
         (13,69,10,pluck,16)],
        [(0,69,10,pluck),(2,72,10,pluck),(4,77,24,vibrato),(10,76,10,pluck),
         (12,72,14,pluck)],
        [(0,67,14,pluck),(4,72,11,pluck),(7,76,16,pluck),(11,74,10,pluck),
         (13,72,12,pluck,18)],
        [(0,77,22,pulse),(5,74,12,pluck),(8,69,11,pluck),(11,72,16,pluck)],
        [(0,70,16,pluck),(4,69,12,pluck),(7,65,26,vibrato)],
        [(2,60,10,pluck,18),(4,64,11,pluck,19),(7,62,23,pulse,20)],
        [(0,64,21,pluck),(8,67,12,pluck,17),(12,64,12,pluck,12)]]] + [rest]
    # A staggered second pulse echoes the bell, then fills its long gaps.
    chords = [(62,65,69), (58,62,65), (53,57,60), (60,64,67)]
    echoes = [bar([(1,a,15,8,6),(5,c,13,8,5),(9,b,17,10,7),
                   (11,c,14,9,5),(14,a,10,8,4)]) for a,b,c in chords]
    shimmer = [phrase([(0,a,18,minor if a == 62 else major),
                       (6,c,12,pluck),(10,b,9,pluck),(13,c,11,pluck)], 15)
               for a,b,c in chords]
    bass = [bar([(0,n,38,35,23),(7,n+12,21,9,11),(10,n+7,26,12,16),
                 (14,n,24,10,15)]) for n in (38,46,41,36)]
    pedal = [bar([(0,n,33,62,18)]) for n in (38,46,41,36)]
    # A soft noise tick and a single distant backbeat leave space for UI sounds.
    ticks = [bar([(s,60,v,5 if v>16 else 2,v//3) for s,v in hits]) for hits in [
        [(0,12),(8,20),(14,8)],
        [(0,16),(3,8),(6,11),(8,29),(10,8),(14,12)],
        [(0,16),(2,8),(6,11),(8,28),(11,9),(13,12),(15,15)]]]
    return score('coreward', 48, [76,43,121,128], [
        (bell, '0123 0153 4523 8107 0123 6857'),
        (echoes + shimmer, '0123 0123 4567 0123 4567 0123'),
        (bass + pedal, '4567 0123 0123 4567 0123 4567'),
        (ticks + [rest], '3300 1112 1112 3330 1112 0033')])


if __name__ == '__main__':
    header = ROOT / 'src/music/themes.hpp'
    content = ('// Generated by tools/music/themes.py from Story fixtures and original drilling motifs.\n'
               '#pragma once\nnamespace music {\n' +
               cascade() + basalt() + pivot() +
               auger() + magma() + ratchet() + '}  // namespace music\n')
    title = ROOT / 'src/music/title.hpp'
    title_content = ('// Generated by tools/music/themes.py for the title preview.\n'
                     '#pragma once\nnamespace music {\n' + coreward() + '}  // namespace music\n')
    if "--check" in sys.argv:
        if header.read_text() != content or title.read_text() != title_content:
            raise SystemExit("Music changed. Run make music-themes and review the new scores.")
    else:
        header.write_text(content)
        title.write_text(title_content)
