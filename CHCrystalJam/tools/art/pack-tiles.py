"""Bake game palette tile faces. Run with Python and Pillow."""
import json
import math
from pathlib import Path
import zipfile

from PIL import Image

ART = Path(__file__).resolve().parent
PALETTE = [tuple(17 * int(c, 16) for c in rgb) for rgb in
           '012 123 235 458 758 4D9 A25 F46 C6F 16C 2CF BFF 9AC F93 FD5 FFE'.split()]


def parts_for(name):
    with zipfile.ZipFile(ART / (name + '.lowpoly')) as archive:
        return json.loads(archive.read('project.json'))['parts']


def wordmark():
    # Undo the modeled slant and double-width pixels to recover 6x7 glyphs.
    rows = [[0]*14 for _ in range(8)]
    for part in parts_for('coreward-wordmark'):
        pos = part['position']
        y = round(6.5 - pos['y']*14)
        width = round(part['scale']['x']*14)
        x = round(pos['x']*14 + 64 - width/2) - 4 - (13-y)//4
        glyph, col = divmod(x, 15)
        assert 0 <= glyph < 8 and col+width <= 12 and not (width%2 or col%2)
        rows[glyph][y] |= ((1 << (width//2))-1) << (6-(col+width)//2)
    for glyph in rows:
        assert glyph[::2] == glyph[1::2]
        yield glyph[::2]


def planet():
    faces = parts_for('planet')[0]['mesh']['faces']
    colors = {f['id']: PALETTE.index(tuple(f['baseColor'][:3])) for f in faces}
    for band in range(12):
        yield [colors[f'world-face-band-{band}-{i}'] for i in range(20)]


def model(name, angle=0):
    """Orthographic XY projection. Tile meshes have flat faces and Z rotations only."""
    parts = parts_for(name)
    output = [0] * 121
    depth = [-100] * 121
    for part in parts:
        p, s, q = (part[key] for key in ('position', 'scale', 'rotation'))
        assert not q['x'] and not q['y']
        phi = angle if part['parentGroupId'] == 'Rotor' else 0
        theta = phi + 2 * math.atan2(q['z'], q['w'])
        verts = {}
        for vertex in part['mesh']['vertices']:
            v = vertex['position']
            a, b = v['x'] * s['x'], v['y'] * s['y']
            verts[vertex['id']] = (
                p['x'] * math.cos(phi) - p['y'] * math.sin(phi) + a * math.cos(theta) - b * math.sin(theta),
                p['x'] * math.sin(phi) + p['y'] * math.cos(phi) + a * math.sin(theta) + b * math.cos(theta),
                p['z'] + v['z'] * s['z'])
        for face in part['mesh']['faces']:
            polygon = [verts[key] for key in face['vertexIds']]
            z = sum(v[2] for v in polygon) / len(polygon)
            for i in range(121):
                x, y = (i % 11 - 5) / 5, (5 - i // 11) / 5
                inside = False
                for j, (a, b, _) in enumerate(polygon):
                    c, d, _ = polygon[j - 1]
                    if (b > y) != (d > y) and x < a + (y-b)*(c-a)/(d-b):
                        inside = not inside
                if inside and z > depth[i]:
                    depth[i] = z
                    output[i] = PALETTE.index(tuple(face['baseColor'][:3]))
    return output


def recolor(pixels, replacements):
    return [replacements.get(c, c) for c in pixels]


# Two-bit indices per tile. Transparent sprites have three visible colors.
# Keep the white sparkle separate so it doesn't consume a permanent slot.
gem_shades = [
    {15: 11},  # Sapphire: ice highlight
    {},        # Ruby
    {11: 15},  # Emerald: white highlight
    {},        # Amethyst
    {6: 13},   # Topaz: orange base
    {6: 7},    # Rose quartz: pink base
    {15: 11},  # Aquamarine: ice highlight
]

tiles = [model(name) for name in ('dirt', 'bedrock', 'basalt', 'stone')]
tiles[2] = recolor(tiles[2], {8: 12})  # Basalt fleck matches its vein.
# Keep the thin top bevel visible at the native 11-pixel resolution.
tiles[3][1:10] = [12] * 9
# Keep green exclusive to the lock so the renderer can gray it out.
tiles += [recolor(model('exit-portal', i * math.pi / 6), {12: 3, 11: 10})
          for i in range(3)]
sheet = Image.open(ART / 'puzzle-gems.png').convert('RGBA')
# Twelve views at 30-degree intervals, starting face-on. Hold the front
# and back for three beats so the symbols are readable between turns.
turn = [0, 0, 1, 2, 3, 4, 5, 6, 6, 6, 7, 8, 9, 10, 11, 0]
assert sheet.size == (24*11, 7*11)
for row in range(7):
    views = []
    for frame in range(0, 24, 2):
        tile = sheet.crop((11*frame, 11*row, 11*frame+11, 11*row+11))
        pixels = [PALETTE.index(rgb[:3]) if rgb[3] else 0 for rgb in tile.getdata()]
        views.append(recolor(pixels, gem_shades[row]))
    if row == 3:
        # The back of the amethyst shows the arrow in reverse. Copy only
        # the clockwise marking from the parallel face, keeping the facets.
        for angle in range(4, 9):
            back, front = views[angle], views[angle-6]
            for y in range(3, 7):
                for x in range(2, 9):
                    i = y*11+x
                    if 15 in (back[i], front[i]):
                        back[i] = front[i]
    tiles.extend(views)

# Tile IDs follow levels::Tile. Share a palette across each animation and
# let identical two-bit shapes share a single copy, even across colors.
groups = [(2,1), (3,1), (9,1), (10,1), (1,3)] + [(i,12) for i in (4,5,6,7,11,12,13)]
palettes = [[0]*4 for _ in range(14)]
first = [0]*14
shapes = []
frame_ids = []
for tile_id, count in groups:
    first[tile_id] = len(frame_ids)
    group = tiles[len(frame_ids):len(frame_ids)+count]
    palette = sorted(set().union(*group))
    assert len(palette) <= 4
    palettes[tile_id] = palette + [0]*(4-len(palette))
    for tile in group:
        shape = [palette.index(c) for c in tile]
        assert len(shape) == 121
        if shape not in shapes:
            shapes.append(shape)
        frame_ids.append(shapes.index(shape))
assert len(frame_ids) == len(tiles) and len(shapes) <= 256

# Sample the left profile of the menu rig. Preserve the canopy and tracks
# at tile scale, and taper the auger to a single bright point.
rig = Image.open(ART / 'driller.png')
remap = {15:0, 0:1, 11:14, 9:13, 8:6, 14:11, 12:10, 6:3, 7:12, 10:15}
profile = [remap[rig.getpixel((80+x, y))]
           for y in (0,1,2,4,5,6,7,8,10,12,13)
           for x in (1,3,5,7,8,9,10,12,14,16,18)]
for y, nose in enumerate(('...C','..CF','.CFC','FCFC','.CFC','..CF','...C'), 2):
    profile[y*11:y*11+4] = ['.123456789ABCDEF'.index(c) for c in nose]


def pack(indices, bits):
    per_byte = 8 // bits
    return [sum(v << (bits*j) for j, v in enumerate(indices[i:i+per_byte]))
            for i in range(0, len(indices), per_byte)]


with (ART.parents[1] / 'src' / 'tiles.hpp').open('w') as out:
    print('// Generated by tools/art/pack-tiles.py. Two-bit pixels, low bits first.', file=out)
    print('#pragma once\n#include <stdint.h>', file=out)
    for name, values in [('tileFirst',first), ('gemTurn',turn), ('tileMap',frame_ids)]:
        print('constexpr uint8_t ' + name + '[] = {' + ','.join(map(str, values)) + '};', file=out)
    for name, rows in [('tilePalette',palettes), ('tileFrames',[pack(shape, 2) for shape in shapes])]:
        print('constexpr uint8_t ' + name + '[][' + str(len(rows[0])) + '] = {', file=out)
        for data in rows:
            print('    {' + ','.join(map(str, data)) + '},', file=out)
        print('};', file=out)
    # The rig retains its full detail at four bits per pixel.
    print('constexpr uint8_t rigPixels[] = {' + ','.join(map(str, pack(profile, 4))) + '};', file=out)
    print('constexpr uint8_t wordmarkRows[8][7] = {', file=out)
    for glyph in wordmark():
        print('    {' + ','.join(map(str, glyph)) + '},', file=out)
    print('};', file=out)

for path in (ART.parents[2] / 'shared/campaign/tiles.js',
             ART.parents[2] / 'web/public/tiles.js'):
    with path.open('w') as out:
        print('// Generated by CHCrystalJam/tools/art/pack-tiles.py.', file=out)
        keys = {c:first[i] for i,c in enumerate(' >d#srga +otqw') if c != ' '}
        print('window.CorewardTiles={first:' + json.dumps(keys) + ',turn:' + json.dumps(turn) + ',frames:[', file=out)
        for tile in tiles + [profile]:
            print('    "' + ''.join('.123456789ABCDEF'[i] for i in tile) + '",', file=out)
        print('],crust:[', file=out)
        for ring in planet():
            print('    ' + json.dumps(ring) + ',', file=out)
        print(']};', file=out)
