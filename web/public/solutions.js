'use strict';
(function (root) {
  var CELL = 24;
  var TIERS = [
    { name: 'Tutorial', title: 'Tutorial', startSlot: 0, start: 1, end: 12, count: 12 },
    { name: 'Medium', title: 'Medium', startSlot: 12, start: 13, end: 26, count: 14 },
    { name: 'Expert', title: 'Expert', startSlot: 26, start: 27, end: 49, count: 23 },
    { name: 'Super Expert', title: 'Super Expert', startSlot: 49, start: 50, end: 250, count: 201 }
  ];
  var PALETTE = ['#012', '#123', '#235', '#458', '#758', '#4D9', '#A25', '#F46', '#C6F', '#16C', '#2CF', '#BFF', '#9AC', '#F93', '#FD5', '#FFE'];
  var GEM_TILES = 'srgatqw';
  var DIRECTION_NAMES = { U: 'Up', D: 'Down', L: 'Left', R: 'Right' };
  var TILE_INFO = [
    { tile: '@', name: 'Rig', label: 'Rig (driller)', shape: 'rig' },
    { tile: '>', name: 'Exit', label: 'Exit', shape: 'chevron' },
    { tile: '.', name: 'Tunnel', label: 'Tunnel', shape: 'rect' },
    { tile: '#', name: 'Bedrock', label: 'Bedrock', shape: 'bars' },
    { tile: 'd', name: 'Dirt', label: 'Dirt', shape: 'rect' },
    { tile: 'o', name: 'Stone', label: 'Stone', shape: 'rect' },
    { tile: '+', name: 'Basalt', label: 'Basalt', shape: 'cross' },
    { tile: 's', name: 'Sapphire', label: 'Sapphire', shape: 'diamond' },
    { tile: 'r', name: 'Ruby', label: 'Ruby', shape: 'circle' },
    { tile: 'g', name: 'Emerald', label: 'Emerald', shape: 'square' },
    { tile: 'a', name: 'Amethyst', label: 'Amethyst crystal', shape: 'crystal-amethyst' },
    { tile: 't', name: 'Topaz', label: 'Topaz crystal', shape: 'crystal-topaz' },
    { tile: 'q', name: 'Rose Quartz', label: 'Rose Quartz crystal', shape: 'crystal-quartz' },
    { tile: 'w', name: 'Aquamarine', label: 'Aquamarine crystal', shape: 'crystal-aquamarine' }
  ];
  var TILE_BY_SYMBOL = {};
  TILE_INFO.forEach(function (t) { TILE_BY_SYMBOL[t.tile] = t; });
  var FACES = {
    a: ['...88888...', '..8FF8888..', '.8F8844488.', '8884FFF4488', '884F444F448', '84F444FFF48', '8444444F448', '.844444448.', '.488444884.', '..4488844..', '....444....'],
    t: ['.....F.....', '....EFE....', 'D...EFE...D', 'FE.DDED.DEF', 'FED.DED.DEF', 'DEEDDEDDDED', '.DEEDEDEED.', '..DEEEEED..', '...DDDDD...', '....6D6....', '.....6.....'],
    q: ['.77.....77.', '7FF7...7FF7', '7F887.788F7', '.788878887.', '..788F887..', '...7FFF7...', '..678F876..', '.678878876.', '67887.78876', '6776...6776', '.66.....66.'],
    w: ['BFFB...BFFB', 'BFFB...BFFB', 'BFAAB.BFAB9', 'ABBAABFAB99', '.9ABAFAA99.', '..99BFA99..', '...9BFA9...', '...9BFA9...', '....BA9....', '....BA9....', '.....9.....']
  };

  function escapeHtml(value) {
    return String(value == null ? '' : value).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;').replace(/'/g, '&#39;');
  }
  function clamp(v, lo, hi) { return Math.max(lo, Math.min(hi, v)); }
  function tierFor(number) {
    var n = Number(number);
    if (!Number.isInteger(n) || n < 1 || n > 250) return null;
    for (var i = 0; i < TIERS.length; i++) if (n >= TIERS[i].start && n <= TIERS[i].end) return TIERS[i];
    return null;
  }
  function parseHash(hash) {
    if (hash == null) return null;
    var s = String(hash);
    if (s.charAt(0) === '#') s = s.slice(1);
    if (!/^[1-9][0-9]*$/.test(s)) return null;
    var n = Number(s);
    if (!Number.isInteger(n) || n < 1 || n > 250) return null;
    // Canonical decimal: no leading zero (regex) and exact round-trip.
    if (String(n) !== s) return null;
    return n;
  }
  function resolvePuzzle(maps, number) {
    if (!Array.isArray(maps)) return null;
    var n = Number(number);
    if (!Number.isInteger(n) || n < 1 || n > 250) return null;
    var slot = n - 1;
    var rec = maps[slot];
    if (rec && rec.slot === slot) return rec;
    for (var i = 0; i < maps.length; i++) if (maps[i] && maps[i].slot === slot) return maps[i];
    return rec || null;
  }
  function primaryLabel(record) {
    if (!record) return '';
    var n = (Number.isInteger(record.slot) ? record.slot + 1 : '');
    return n ? String(n) : '';
  }
  function directoryEntries(maps) {
    if (!Array.isArray(maps)) return [];
    return maps.slice().sort(function (a, b) { return a.slot - b.slot; }).map(function (rec) {
      var number = rec.slot + 1;
      var tier = tierFor(number);
      return {
        slot: rec.slot, number: number, id: rec.id || '', name: rec.name || '',
        tier: tier ? tier.name : '', tierName: tier ? tier.name : '',
        href: '#' + number, label: number + ' — ' + (rec.name || ''),
        text: number + '. ' + (rec.name || ''), primaryLabel: String(number)
      };
    });
  }
  function searchPuzzles(entries, query) {
    var list = Array.isArray(entries) ? entries : [];
    var q = String(query == null ? '' : query).trim().toLowerCase();
    if (!q) return list.slice();
    return list.filter(function (e) {
      var hay = [e.number, e.name, e.id, e.label, e.text].join(' ').toLowerCase();
      return hay.indexOf(q) !== -1;
    });
  }
  function dimensions(record) {
    var width = record && record.rows && record.rows[0] ? record.rows[0].length : 0;
    var height = record && record.rows ? record.rows.length : 0;
    return { width: width, height: height, cols: width, rows: height };
  }
  function initialBoard(record) {
    return record.rows.join('').replace('@', '.').split('');
  }
  function gemsLeftIn(board) {
    var n = 0;
    for (var i = 0; i < board.length; i++) if (GEM_TILES.indexOf(board[i]) !== -1) n++;
    return n;
  }
  function exitIndexOf(record) {
    return record.rows.join('').indexOf('>');
  }
  function clampStep(record, step) {
    var max = record && record.route ? record.route.length : 0;
    var s = Number(step);
    if (!Number.isFinite(s)) s = 0;
    return clamp(Math.trunc(s), 0, max);
  }
  function reconstructBoard(record, step) {
    var k = clampStep(record, step);
    var board = initialBoard(record);
    var costSum = 0;
    for (var i = 1; i <= k; i++) {
      var st = record.steps[i];
      if (!st) break;
      costSum += st.cost || 0;
      var changes = st.changes || [];
      for (var j = 0; j < changes.length; j++) board[changes[j][0]] = changes[j][1];
    }
    var pos = record.steps && record.steps[k] ? record.steps[k].pos : record.start;
    var gems = gemsLeftIn(board);
    return {
      board: board, pos: pos, step: k,
      energy: record.limit - costSum, remainingEnergy: record.limit - costSum,
      gemsLeft: gems, exitIndex: exitIndexOf(record), exitOpen: gems === 0,
      won: k === record.route.length && gems === 0
    };
  }
  function energyAfter(record, k) {
    var sum = 0;
    for (var i = 1; i <= k; i++) sum += (record.steps[i] && record.steps[i].cost) || 0;
    return record.limit - sum;
  }
  function moveInfo(record, k) {
    if (!record || !record.route || k < 1 || k > record.route.length) return null;
    var dirCode = record.route[k - 1];
    var cost = record.steps[k] ? record.steps[k].cost : 0;
    var drill = cost > 0;
    var remaining = energyAfter(record, k);
    return {
      move: k, step: k, direction: dirCode, directionCode: dirCode,
      directionName: DIRECTION_NAMES[dirCode] || dirCode,
      cost: cost, drill: drill, walk: !drill,
      action: drill ? 'Aim + A (drill)' : 'Walk',
      label: drill ? 'Aim + A (drill)' : 'Walk',
      remainingEnergy: remaining, energy: remaining,
      from: record.steps[k - 1] ? record.steps[k - 1].pos : null,
      to: record.steps[k] ? record.steps[k].pos : null
    };
  }
  function hintFor(record, step) {
    if (!record) return { solved: false, text: '', move: null };
    var k = clampStep(record, step);
    if (k >= record.route.length) {
      return { solved: true, won: true, text: 'Solved! Puzzle complete.', move: null, step: k };
    }
    var info = moveInfo(record, k + 1);
    return {
      solved: false, won: false, move: info.move, step: k, info: info,
      text: 'Next: ' + info.directionName + ' — ' + info.action + ', cost ' + info.cost
    };
  }
  function visitCounts(record) {
    var counts = {};
    if (!record || !record.steps) return counts;
    record.steps.forEach(function (s) { counts[s.pos] = (counts[s.pos] || 0) + 1; });
    return counts;
  }
  function crowdedCells(record) {
    var counts = visitCounts(record);
    return Object.keys(counts).filter(function (c) { return counts[c] > 1; }).map(Number).sort(function (a, b) { return a - b; });
  }
  function isCrowded(record, cell) {
    var counts = visitCounts(record);
    return (counts[cell] || 0) > 1;
  }
  function cellGeometry(recordOrWidth, index) {
    var width, height = null;
    if (typeof recordOrWidth === 'number') width = recordOrWidth;
    else { var d = dimensions(recordOrWidth); width = d.width; height = d.height; }
    var col = width ? index % width : 0;
    var row = width ? Math.floor(index / width) : 0;
    var x = col * CELL, y = row * CELL;
    return { index: index, col: col, row: row, x: x, y: y, cx: x + CELL / 2, cy: y + CELL / 2, width: CELL, height: CELL, cell: CELL };
  }
  function cellCenter(recordOrWidth, index) {
    var g = cellGeometry(recordOrWidth, index);
    return { x: g.cx, y: g.cy, cx: g.cx, cy: g.cy, col: g.col, row: g.row };
  }
  function segmentKey(a, b) { return a < b ? a + '>' + b : b + '>' + a; }
  function segmentLaneOffsets(record) {
    var seen = {}, out = {};
    if (!record || !record.steps) return out;
    var d = dimensions(record);
    for (var k = 1; k < record.steps.length; k++) {
      var from = record.steps[k - 1].pos, to = record.steps[k].pos;
      var key = segmentKey(from, to);
      var lane = seen[key] || 0;
      seen[key] = lane + 1;
      var dx = (to % d.width) - (from % d.width);
      var dy = Math.floor(to / d.width) - Math.floor(from / d.width);
      // Perpendicular unit (axis moves): reverse moves flip side.
      var px = -dy, py = dx;
      var offset = lane * 3;
      out[k] = { move: k, lane: lane, occurrence: lane, offset: offset, dx: offset * px, dy: offset * py, from: from, to: to, key: key };
    }
    return out;
  }
  function laneOffsetFor(record, k) {
    var all = segmentLaneOffsets(record);
    return all[k] || { move: k, lane: 0, occurrence: 0, offset: 0, dx: 0, dy: 0 };
  }
  var PIX = CELL / 12;
  var TILES = (root && root.CorewardTiles) || (typeof window !== 'undefined' && window.CorewardTiles) || (typeof globalThis !== 'undefined' && globalThis.CorewardTiles) || null;
  function newGrid(w, h) {
    var g = { w: w, h: h, d: [] };
    for (var i = 0; i < w * h; i++) g.d[i] = -1;
    return g;
  }
  function gridPut(g, x, y, c) {
    x = Math.round(x); y = Math.round(y);
    if (x >= 0 && x < g.w && y >= 0 && y < g.h) g.d[y * g.w + x] = c;
  }
  function gridRect(g, x, y, w, h, c) {
    for (var j = 0; j < h; j++) for (var i = 0; i < w; i++) gridPut(g, x + i, y + j, c);
  }
  function gridHLine(g, x, y, w, c) { for (var i = 0; i < w; i++) gridPut(g, x + i, y, c); }
  function gridVLine(g, x, y, h, c) { for (var j = 0; j < h; j++) gridPut(g, x, y + j, c); }
  function gridLine(g, x0, y0, x1, y1, c) {
    var dx = Math.abs(x1 - x0), sx = x0 < x1 ? 1 : -1;
    var dy = -Math.abs(y1 - y0), sy = y0 < y1 ? 1 : -1;
    var err = dx + dy;
    for (;;) {
      gridPut(g, x0, y0, c);
      if (x0 === x1 && y0 === y1) break;
      var e2 = 2 * err;
      if (e2 >= dy) { err += dy; x0 += sx; }
      if (e2 <= dx) { err += dx; y0 += sy; }
    }
  }
  function gridCorners(g, x, y, size, t, c) {
    gridHLine(g, x, y, t, c);
    gridVLine(g, x, y, t, c);
    gridHLine(g, x + size - t, y, t, c);
    gridVLine(g, x + size - 1, y, t, c);
    gridHLine(g, x, y + size - 1, t, c);
    gridVLine(g, x, y + size - t, t, c);
    gridHLine(g, x + size - t, y + size - 1, t, c);
    gridVLine(g, x + size - 1, y + size - t, t, c);
  }
  function gridRects(g, ox, oy) {
    var out = '';
    for (var y = 0; y < g.h; y++) {
      var start = -1, color = -1;
      for (var x = 0; x <= g.w; x++) {
        var c = x < g.w ? g.d[y * g.w + x] : -2;
        if (c !== color) {
          if (color >= 0) {
            out += '<rect x="' + (ox + start * PIX) + '" y="' + (oy + y * PIX) + '" width="' + ((x - start) * PIX) + '" height="' + PIX + '" fill="' + PALETTE[color] + '"/>';
          }
          start = x; color = c;
        }
      }
    }
    return out;
  }
  function faceIndex(ch) {
    return ch >= 'A' && ch <= 'F' ? ch.charCodeAt(0) - 65 + 10 : parseInt(ch, 16);
  }
  function faceColor(ch) {
    return PALETTE[faceIndex(ch)] || PALETTE[15];
  }
  function gridGem(g, cx, cy, radius, color) {
    for (var dy = -radius; dy <= radius; dy++) {
      var span = radius - Math.abs(dy);
      for (var dx = -span; dx <= span; dx++) {
        var shade = dx < 0 && dy <= 0 ? color + 2 : (dy > 0 && dx >= 0 ? color : color + 1);
        gridPut(g, cx + dx, cy + dy, shade);
      }
    }
    gridPut(g, cx - 1, cy - radius + 1, 15);
  }
  function gridCrystal(g, tile) {
    var face = FACES[tile];
    for (var r = 0; r < 11; r++) {
      for (var c = 0; c < 11; c++) {
        var ch = face[r].charAt(c);
        if (ch !== '.') gridPut(g, 1 + c, 1 + r, faceIndex(ch));
      }
    }
  }
  function rigGrid(dx, dy, flash) {
    var g = newGrid(16, 16);
    gridRect(g, 2, 2, 9, 9, 13);
    gridRect(g, 2, 2, 9, 1, 14);
    gridRect(g, 3, 4, 7, 5, 0);
    gridRect(g, 4, 5, 5, 2, 10);
    gridPut(g, 4, 5, 15);
    for (var j = 0; j < 4; j++) {
      for (var k = j - 3; k <= 3 - j; k++) {
        gridPut(g, 6 + dx * (4 + j) + dy * k, 6 + dy * (4 + j) + dx * k, ((j + (flash || 0)) & 1) ? 12 : 15);
      }
    }
    return g;
  }
  function spriteTileGrid(tile, opts) {
    if (!TILES || !TILES.first || TILES.first[tile] === undefined) return null;
    var g = newGrid(12, 12);
    var frame = TILES.frames[TILES.first[tile]];
    var open = !!(opts && opts.exitOpen);
    for (var y = 0; y < 11; y++) {
      for (var x = 0; x < 11; x++) {
        var ch = frame.charAt(y * 11 + x);
        if (ch === '.') continue;
        var c = faceIndex(ch);
        if (tile === '>' && !open && c === 5) c = 12;
        gridPut(g, 1 + x, 1 + y, c);
      }
    }
    return g;
  }
  function spriteRigGrid() {
    if (!TILES || !TILES.frames) return null;
    var g = newGrid(12, 12);
    var frame = TILES.frames[TILES.frames.length - 1];
    for (var y = 0; y < 11; y++) {
      for (var x = 0; x < 11; x++) {
        var ch = frame.charAt(y * 11 + x);
        if (ch !== '.') gridPut(g, 1 + x, 1 + y, faceIndex(ch));
      }
    }
    return g;
  }
  function tileGrid(tile, index, opts) {
    opts = opts || {};
    var sprite = spriteTileGrid(tile, opts);
    if (sprite) return sprite;
    var g = newGrid(12, 12);
    var cell = Number(index) || 0;
    if (tile === '>') {
      var col = opts.exitOpen ? 5 : 12;
      gridCorners(g, 1, 1, 11, 3, col);
      for (var j = -3; j <= 3; j++) gridVLine(g, 6 + j, 7 - Math.abs(j), 2, col);
    } else if (tile === 'd') {
      gridRect(g, 0, 0, 12, 12, 1);
      gridRect(g, 1, 1, 11, 11, 2);
      gridHLine(g, 1, 1, 10, 3);
      gridPut(g, 3 + cell % 6, 7, 3);
      gridPut(g, 8, 4 + cell % 5, 1);
    } else if (tile === 'o') {
      gridRect(g, 1, 1, 11, 11, 3);
      gridHLine(g, 2, 1, 9, 12);
      gridLine(g, 2, 7, 5, 4, 2);
      gridLine(g, 6, 9, 9, 6, 2);
    } else if (tile === '+') {
      gridRect(g, 1, 1, 11, 11, 4);
      gridLine(g, 2, 7, 7, 2, 12);
      gridLine(g, 6, 10, 10, 6, 2);
      gridLine(g, 2, 10, 10, 2, 2);
    } else if (tile === '#') {
      gridRect(g, 1, 1, 11, 11, 1);
      for (var j2 = 2; j2 <= 10; j2 += 4) gridRect(g, j2, 2, 2, 9, 3);
    } else if (tile === 's') {
      gridGem(g, 6, 6, 5, 9);
    } else if (tile === 'r') {
      for (var dy = -5; dy <= 5; dy++) for (var dx = -5; dx <= 5; dx++)
        if (dx * dx + dy * dy <= 25) gridPut(g, 6 + dx, 6 + dy, 6);
      for (var dy2 = -4; dy2 <= 4; dy2++) for (var dx2 = -4; dx2 <= 4; dx2++)
        if (dx2 * dx2 + dy2 * dy2 <= 16) gridPut(g, 6 + dx2, 6 + dy2, 7);
      gridHLine(g, 3, 5, 5, 15);
      gridVLine(g, 5, 3, 5, 15);
      gridPut(g, 5, 5, 15);
    } else if (tile === 'g') {
      gridRect(g, 2, 2, 9, 9, 5);
      gridRect(g, 4, 4, 5, 5, 1);
      gridPut(g, 3, 3, 15);
    } else if (FACES[tile]) {
      gridCrystal(g, tile);
    } else {
      gridPut(g, 6, 6, 2);
    }
    if ((tile === 's' || tile === 'r' || tile === 'g') && (cell * 7) % 159 < 4) {
      gridHLine(g, 2, 4, 5, 15);
      gridVLine(g, 4, 2, 5, 15);
      gridPut(g, 4, 4, 15);
    }
    return g;
  }
  function tileMarkup(tile, index, x, y, opts) {
    opts = opts || {};
    var info = TILE_BY_SYMBOL[tile] || { name: 'Tunnel', shape: 'rect' };
    var cls = 'tile tile-' + info.name.toLowerCase().replace(/[^a-z0-9]+/g, '-') + ' tile-shape-' + info.shape;
    if (tile === '>') cls += opts.exitOpen ? ' exit-open' : ' exit-closed';
    if (tile === '@') cls += ' tile-rig';
    var inner = '<rect x="' + x + '" y="' + y + '" width="' + CELL + '" height="' + CELL + '" fill="' + PALETTE[0] + '"/>';
    if (tile === '@') {
      inner += '<g transform="translate(' + x + ',' + y + ')">' + gridRects(spriteRigGrid() || rigGrid(1, 0, 0), 0, 0) + '</g>';
    } else {
      inner += gridRects(tileGrid(tile, index, opts), x, y);
    }
    var tileAttr = tile === '>' ? '>' : escapeHtml(tile);
    return '<g class="' + cls + '" data-tile="' + tileAttr + '" data-shape="' + escapeHtml(info.shape) + '" data-cell="' + index + '">' + inner + '</g>';
  }
  function rigMarkup(record, state) {
    var g = cellGeometry(record, state.pos);
    return '<g class="rig rig-marker" data-shape="rig" data-tile="@" data-cell="' + state.pos + '">' +
      '<g transform="translate(' + g.x + ',' + g.y + ')">' + gridRects(spriteRigGrid() || rigGrid(1, 0, 0), 0, 0) + '</g>' +
      '</g>';
  }
  function renderBoardSVG(record, step, opts) {
    opts = opts || {};
    var k = clampStep(record, step || 0);
    var state = reconstructBoard(record, k);
    var d = dimensions(record);
    var number = record.slot + 1;
    var label = 'Puzzle ' + number + ': ' + (record.name || '') + ', board at step ' + k + ' of ' + record.route.length;
    var parts = '';
    for (var i = 0; i < state.board.length; i++) {
      var g = cellGeometry(record, i);
      parts += tileMarkup(state.board[i], i, g.x, g.y, { exitOpen: state.exitOpen });
    }
    if (opts.showRig !== false) parts += rigMarkup(record, state);
    return '<svg class="board-svg" viewBox="0 0 ' + (d.width * CELL) + ' ' + (d.height * CELL) + '" width="' + (d.width * CELL) + '" height="' + (d.height * CELL) + '" role="img" aria-label="' + escapeHtml(label) + '">' +
      '<title>' + escapeHtml(label) + '</title><desc>Board for puzzle ' + number + ' at step ' + k + '.</desc>' + parts + '</svg>';
  }
  function routeBadges(record, step) {
    var kStep = clampStep(record, step || 0);
    var counts = visitCounts(record);
    var lanes = segmentLaneOffsets(record);
    var byCell = {};
    var d = dimensions(record);
    function badgeFor(move, isCurrent) {
      var cell = record.steps[move].pos;
      var lane = lanes[move] || { dx: 0, dy: 0 };
      var c = cellGeometry(record, cell);
      return { move: move, step: move, cell: cell, x: c.cx + lane.dx, y: c.cy + lane.dy, cx: c.cx + lane.dx, cy: c.cy + lane.dy, current: !!isCurrent, col: c.col, row: c.row };
    }
    for (var k = 1; k <= record.route.length; k++) {
      var info = moveInfo(record, k);
      if (!info || !info.drill) continue;
      var cell = info.to;
      if ((counts[cell] || 0) > 1) continue; // crowded: paid badges suppressed
      if (!byCell[cell]) byCell[cell] = badgeFor(k, k === kStep);
    }
    if (kStep > 0) {
      var curCell = record.steps[kStep].pos;
      byCell[curCell] = badgeFor(kStep, true);
    }
    return Object.keys(byCell).map(function (c) { return byCell[c]; }).sort(function (a, b) { return a.move - b.move; });
  }
  function renderRouteSVG(record, step, opts) {
    opts = opts || {};
    var kStep = clampStep(record, step || 0);
    var d = dimensions(record);
    var W = d.width * CELL, H = d.height * CELL;
    var number = record.slot + 1;
    var label = 'Solution route for puzzle ' + number + ' at step ' + kStep;
    var revealed = opts.revealed === true || opts.overview === true || opts.showRoute === true;
    if (!revealed) {
      return '<svg class="route-svg route-hidden" viewBox="0 0 ' + W + ' ' + H + '" width="' + W + '" height="' + H + '" role="img" aria-label="' + escapeHtml(label + ' (hidden)') + '"><title>' + escapeHtml(label) + ', hidden</title><desc>No route shown.</desc></svg>';
    }
    var lanes = segmentLaneOffsets(record);
    var segs = '';
    for (var k = 1; k <= record.route.length; k++) {
      var from = cellGeometry(record, record.steps[k - 1].pos);
      var to = cellGeometry(record, record.steps[k].pos);
      var lane = lanes[k] || { dx: 0, dy: 0 };
      var cls = k < kStep ? 'route-segment route-traversed' : (k === kStep ? 'route-segment route-current' : 'route-segment route-upcoming');
      var dataLane = lane.lane || 0;
      segs += '<line class="' + cls + '" data-step="' + k + '" data-move="' + k + '" data-lane="' + dataLane + '" x1="' + (from.cx + lane.dx) + '" y1="' + (from.cy + lane.dy) + '" x2="' + (to.cx + lane.dx) + '" y2="' + (to.cy + lane.dy) + '" marker-end="url(#route-arrow)"/>';
    }
    var badges = routeBadges(record, kStep);
    var badgeMarkup = '';
    badges.forEach(function (b) {
      var cls = b.current ? 'route-badge route-badge-current' : 'route-badge route-badge-paid';
      badgeMarkup += '<g class="' + cls + '" role="button" tabindex="0" data-step="' + b.move + '" data-move="' + b.move + '" data-cell="' + b.cell + '" aria-label="Jump to move ' + b.move + '">' +
        '<circle cx="' + b.x + '" cy="' + b.y + '" r="8"/><text x="' + b.x + '" y="' + (b.y + 4) + '" text-anchor="middle">' + b.move + '</text></g>';
    });
    return '<svg class="route-svg" viewBox="0 0 ' + W + ' ' + H + '" width="' + W + '" height="' + H + '" role="group" aria-label="' + escapeHtml(label) + '">' +
      '<title>' + escapeHtml(label) + '</title><desc>Route with ' + record.route.length + ' moves. Badges are numbered by move.</desc>' +
      '<defs><marker id="route-arrow" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="4" markerHeight="4" orient="auto-start-reverse"><path d="M 0 0 L 10 5 L 0 10 z" fill="context-stroke"/></marker></defs>' +
      '<g class="route-group">' + segs + '</g><g class="route-badges">' + badgeMarkup + '</g></svg>';
  }
  function renderTileSVG(tile, opts) {
    opts = opts || {};
    var info = TILE_BY_SYMBOL[tile] || TILE_INFO[2];
    var displayTile = tile === '@' ? '@' : tile;
    var inner = tileMarkup(displayTile, 0, 0, 0, { exitOpen: opts.exitOpen });
    return '<svg class="legend-swatch" viewBox="0 0 ' + CELL + ' ' + CELL + '" width="' + CELL + '" height="' + CELL + '" role="img" aria-label="' + escapeHtml(info.label) + '"><title>' + escapeHtml(info.label) + '</title>' + inner + '</svg>';
  }
  function renderLegendSVG() {
    var parts = '';
    TILE_INFO.forEach(function (t, idx) {
      var x = (idx % 7) * CELL, y = Math.floor(idx / 7) * CELL;
      parts += '<g transform="translate(' + x + ',' + y + ')">' + tileMarkup(t.tile, idx, 0, 0, { exitOpen: true }) + '</g>';
    });
    return '<svg class="legend-svg" viewBox="0 0 ' + (7 * CELL) + ' ' + (2 * CELL) + '" width="' + (7 * CELL) + '" height="' + (2 * CELL) + '" role="img" aria-label="Tile legend">' +
      '<title>Tile legend</title><desc>' + TILE_INFO.map(function (t) { return t.label; }).join(', ') + '.</desc>' + parts + '</svg>';
  }
  function renderLegendHTML() {
    var items = TILE_INFO.map(function (t) {
      return '<li><span class="legend-symbol">' + escapeHtml(t.tile === '@' ? '@' : t.tile) + '</span>' + renderTileSVG(t.tile, { exitOpen: true }) + '<span>' + escapeHtml(t.label) + '</span></li>';
    }).join('');
    return '<ul class="legend-list">' + items + '</ul>';
  }
  // --- Pure guide controller ---
  function createGuideState(record) {
    return {
      record: record || null,
      number: record ? record.slot + 1 : null,
      step: 0, revealed: false, hint: false, playing: false
    };
  }
  function createGuide(record) { return createGuideState(record); }
  function navigateGuide(state, record) {
    state.record = record || null;
    state.number = record ? record.slot + 1 : null;
    state.step = 0; state.revealed = false; state.hint = false; state.playing = false;
    return state;
  }
  function selectPuzzle(state, record) { return navigateGuide(state, record); }
  function showSolution(state) { state.revealed = true; state.hint = false; state.step = 0; state.playing = false; return state; }
  function showFullSolution(state) { return showSolution(state); }
  function showHint(state) { state.hint = true; return state; }
  function hideSolution(state) { state.playing = false; state.step = 0; state.revealed = false; state.hint = false; return state; }
  function resetGuide(state) { state.playing = false; state.step = 0; return state; }
  function clampForState(state) {
    var max = state.record ? state.record.route.length : 0;
    state.step = clamp(Math.trunc(Number(state.step) || 0), 0, max);
    if (state.step >= max && max > 0) state.playing = false;
    return state.step;
  }
  function seekGuide(state, step) {
    state.playing = false;
    state.step = clampStep(state.record, step);
    clampForState(state);
    return state;
  }
  function seekStep(state, step) { return seekGuide(state, step); }
  function stepGuide(state, delta) {
    state.playing = false;
    var max = state.record ? state.record.route.length : 0;
    state.step = clamp((Number(state.step) || 0) + (Number(delta) || 0), 0, max);
    clampForState(state);
    return state;
  }
  function stepForward(state) { return stepGuide(state, 1); }
  function stepBack(state) { return stepGuide(state, -1); }
  function pauseGuide(state) { state.playing = false; return state; }
  function playGuide(state) {
    if (!state.record) return state;
    if (state.step >= state.record.route.length) state.step = 0; // explicit replay request
    state.playing = true;
    if (!state.revealed) state.revealed = true;
    return state;
  }
  function togglePlay(state) {
    if (state.playing) { state.playing = false; } else { playGuide(state); }
    return state;
  }
  function advanceGuide(state) {
    if (!state.playing || !state.record) return state;
    if (state.step < state.record.route.length) state.step++;
    if (state.step >= state.record.route.length) state.playing = false;
    return state;
  }
  function advancePlayback(state) { return advanceGuide(state); }
  function tickGuide(state) { return advanceGuide(state); }
  function guideStatusText(state) {
    var rec = state.record;
    if (!rec) return 'Select a puzzle from the directory.';
    var st = reconstructBoard(rec, state.step);
    var d = dimensions(rec);
    var col = d.width ? st.pos % d.width : 0;
    var row = d.width ? Math.floor(st.pos / d.width) : 0;
    if (state.step >= rec.route.length) {
      return 'Solved! Move ' + rec.route.length + ' of ' + rec.route.length + ', position row ' + (row + 1) + ', column ' + (col + 1) + ', ' + st.energy + ' energy remaining.';
    }
    if (state.step === 0) {
      return 'Step 0 of ' + rec.route.length + ', position row ' + (row + 1) + ', column ' + (col + 1) + ', ' + st.energy + ' energy remaining.';
    }
    var info = moveInfo(rec, state.step);
    return 'Move ' + info.move + ' of ' + rec.route.length + ': ' + info.directionName + ', ' + (info.drill ? 'Aim + A (drill)' : 'Walk') + ', cost ' + info.cost + ', ' + info.remainingEnergy + ' energy remaining, position row ' + (row + 1) + ', column ' + (col + 1) + '.';
  }
  function moveList(record) {
    if (!record) return [];
    var out = [];
    for (var k = 1; k <= record.route.length; k++) out.push(moveInfo(record, k));
    return out;
  }
  function loadMaps(url, fetchImpl) {
    var f = fetchImpl || (typeof fetch !== 'undefined' ? fetch : null);
    if (!f) return Promise.reject(new Error('fetch unavailable'));
    return Promise.resolve().then(function () { return f(url); }).then(function (res) {
      if (res && typeof res.ok === 'boolean' && !res.ok) throw new Error('Failed to load maps: ' + (res.status || 'error'));
      if (!res || typeof res.json !== 'function') throw new Error('Failed to load maps: invalid response');
      return res.json();
    }).then(function (data) {
      if (!Array.isArray(data)) throw new Error('Failed to load maps: expected an array');
      return data;
    });
  }

  var api = {
    CELL: CELL, TIERS: TIERS, PALETTE: PALETTE, TILE_INFO: TILE_INFO, LEGEND: TILE_INFO,
    GEM_TILES: GEM_TILES, DIRECTION_NAMES: DIRECTION_NAMES, FACES: FACES,
    escapeHtml: escapeHtml, tierFor: tierFor, parseHash: parseHash, resolvePuzzle: resolvePuzzle,
    primaryLabel: primaryLabel, directoryEntries: directoryEntries, searchPuzzles: searchPuzzles,
    dimensions: dimensions, initialBoard: initialBoard, reconstructBoard: reconstructBoard,
    moveInfo: moveInfo, hintFor: hintFor, visitCounts: visitCounts, visits: visitCounts,
    crowdedCells: crowdedCells, isCrowded: isCrowded,
    cellCenter: cellCenter, cellGeometry: cellGeometry,
    segmentLaneOffsets: segmentLaneOffsets, laneOffsetFor: laneOffsetFor,
    renderBoardSVG: renderBoardSVG, renderRouteSVG: renderRouteSVG,
    renderLegendHTML: renderLegendHTML, renderLegendSVG: renderLegendSVG, renderTileSVG: renderTileSVG,
    createGuideState: createGuideState, createGuide: createGuide,
    navigateGuide: navigateGuide, selectPuzzle: selectPuzzle, selectGuide: navigateGuide,
    showSolution: showSolution, showFullSolution: showFullSolution, showHint: showHint,
    hideSolution: hideSolution, resetGuide: resetGuide,
    seekGuide: seekGuide, seekStep: seekStep, stepGuide: stepGuide,
    stepForward: stepForward, stepBack: stepBack, nextStep: stepForward, prevStep: stepBack,
    playGuide: playGuide, pauseGuide: pauseGuide, togglePlay: togglePlay, togglePlayGuide: togglePlay,
    advanceGuide: advanceGuide, advancePlayback: advancePlayback, tickGuide: tickGuide,
    guideStatusText: guideStatusText, moveList: moveList, loadMaps: loadMaps,
    tileMarkup: tileMarkup
  };

  if (typeof module !== 'undefined' && module.exports) module.exports = api;
  if (root) root.CorewardSolutions = api;

  // --- Browser bootstrap ---
  if (typeof document !== 'undefined') {
    var appEl = document.getElementById && document.getElementById('solutions-app');
    if (appEl) initDom(appEl);
  }
  function initDom(appEl) {
    var state = createGuideState(null);
    var maps = null;
    var timer = null;
    function $(id) { return document.getElementById(id); }
    var els = {
      directory: $('solutions-directory'), search: $('puzzle-search'), count: $('search-count'),
      noResults: $('search-no-results'), guide: $('solution-guide'), heading: $('selected-heading'),
      info: $('selected-info'), boardWrap: $('board-wrap'), routeWrap: $('route-wrap'),
      hintText: $('hint-text'), status: $('step-status'), slider: $('step-slider'), output: $('step-output'),
      moveListEl: $('move-list'), moveListWrap: $('move-list-wrap'), legend: $('tile-legend'),
      errorBox: $('maps-error'), errorText: $('maps-error-text'), retry: $('retry-button'),
      landing: $('directory-landing'), prevPuzzle: $('prev-puzzle'), nextPuzzle: $('next-puzzle'),
      hintBtn: $('show-hint'), showBtn: $('show-full-solution'), hideBtn: $('hide-solution'),
      backBtn: $('step-back'), nextBtn: $('step-next'), playBtn: $('play-pause'), resetBtn: $('reset-guide')
    };
    if (els.legend) els.legend.innerHTML = renderLegendHTML();
    function stopTimerFromState() {
      if (!state.playing && timer) { clearInterval(timer); timer = null; }
      if (state.playing && !timer) {
        timer = setInterval(function () {
          advanceGuide(state);
          render();
          if (!state.playing && timer) { clearInterval(timer); timer = null; }
        }, 700);
      }
    }
    function renderDirectory() {
      if (!els.directory || !maps) return;
      var entries = directoryEntries(maps);
      var html = '';
      TIERS.forEach(function (tier) {
        var inTier = entries.filter(function (e) { return e.number >= tier.start && e.number <= tier.end; });
        html += '<section class="tier-group" aria-labelledby="tier-' + tier.start + '"><h3 id="tier-' + tier.start + '">' + escapeHtml(tier.name) + ' (' + inTier.length + ')</h3><ul class="directory-list">';
        inTier.forEach(function (e) {
          html += '<li data-number="' + e.number + '" data-name="' + escapeHtml(e.name.toLowerCase()) + '" data-id="' + escapeHtml(e.id.toLowerCase()) + '"><a href="' + e.href + '"><strong>' + e.number + '</strong> ' + escapeHtml(e.name) + '</a></li>';
        });
        html += '</ul></section>';
      });
      els.directory.innerHTML = html;
      applySearch();
    }
    function applySearch() {
      if (!els.directory) return;
      var q = els.search ? els.search.value.trim().toLowerCase() : '';
      var visible = 0;
      var items = els.directory.querySelectorAll('li[data-number]');
      Array.prototype.forEach.call(items, function (li) {
        var hay = (li.getAttribute('data-number') + ' ' + (li.getAttribute('data-name') || '') + ' ' + (li.getAttribute('data-id') || '')).toLowerCase();
        var show = !q || hay.indexOf(q) !== -1;
        li.hidden = !show;
        if (show) visible++;
      });
      var total = items.length || (maps ? maps.length : 0);
      if (els.count) els.count.textContent = visible + ' of ' + total + ' puzzles shown';
      if (els.noResults) els.noResults.hidden = visible !== 0;
    }
    function renderMoveList() {
      if (!els.moveListEl || !els.moveListWrap) return;
      if (!state.record || !state.revealed) {
        els.moveListEl.innerHTML = '';
        els.moveListWrap.hidden = true;
        return;
      }
      els.moveListWrap.hidden = false;
      var html = '';
      moveList(state.record).forEach(function (info) {
        var current = info.move === state.step;
        html += '<li><button type="button" class="move-item' + (current ? ' move-current' : '') + '" data-step="' + info.move + '"' +
          (current ? ' aria-current="step"' : '') + '>Move ' + info.move + ': ' + info.directionName + ' — ' + escapeHtml(info.action) +
          ', cost ' + info.cost + ', ' + info.remainingEnergy + ' energy remaining</button></li>';
      });
      els.moveListEl.innerHTML = html;
    }
    function render() {
      stopTimerFromState();
      var rec = state.record;
      if (!rec) {
        if (els.guide) els.guide.hidden = true;
        if (els.landing) els.landing.hidden = false;
        return;
      }
      if (els.landing) els.landing.hidden = true;
      if (els.guide) els.guide.hidden = false;
      if (els.heading) els.heading.textContent = 'Puzzle ' + (rec.slot + 1) + ': ' + rec.name;
      if (els.info) {
        var tier = tierFor(rec.slot + 1);
        els.info.textContent = 'Puzzle ' + (rec.slot + 1) + ' of 250' + (tier ? ' — ' + tier.name : '') +
          '. Energy limit ' + rec.limit + '. Route length ' + rec.route.length + ' moves.';
      }
      if (els.boardWrap) els.boardWrap.innerHTML = renderBoardSVG(rec, state.step);
      if (els.routeWrap) {
        els.routeWrap.innerHTML = state.revealed ? renderRouteSVG(rec, state.step, { revealed: true }) : renderRouteSVG(rec, state.step);
      }
      renderMoveList();
      if (els.slider) {
        els.slider.max = String(rec.route.length);
        els.slider.value = String(state.step);
        els.slider.disabled = false;
      }
      if (els.output) els.output.textContent = 'Step ' + state.step + ' of ' + rec.route.length;
    if (els.hintText) els.hintText.textContent = state.hint ? hintFor(rec, state.step).text : '';
      if (els.status) els.status.textContent = guideStatusText(state);
      if (els.playBtn) els.playBtn.textContent = state.playing ? 'Pause' : 'Play';
      if (els.playBtn) els.playBtn.disabled = !state.revealed;
      if (els.backBtn) els.backBtn.disabled = state.step <= 0;
      if (els.nextBtn) els.nextBtn.disabled = state.step >= rec.route.length;
      if (els.resetBtn) els.resetBtn.disabled = false;
      if (els.hideBtn) els.hideBtn.disabled = !(state.revealed || state.hint);
      if (els.prevPuzzle) {
        var n = rec.slot + 1;
        els.prevPuzzle.href = '#' + Math.max(1, n - 1);
        els.prevPuzzle.setAttribute('aria-disabled', n <= 1 ? 'true' : 'false');
        els.prevPuzzle.classList.toggle('is-disabled', n <= 1);
      }
      if (els.nextPuzzle) {
        var n2 = rec.slot + 1;
        els.nextPuzzle.href = '#' + Math.min(250, n2 + 1);
        els.nextPuzzle.setAttribute('aria-disabled', n2 >= 250 ? 'true' : 'false');
        els.nextPuzzle.classList.toggle('is-disabled', n2 >= 250);
      }
    }
    function applyHash() {
      var num = parseHash(window.location.hash);
      if (!maps) { render(); return; }
      if (num == null) {
        navigateGuide(state, null);
        if (els.landing) els.landing.hidden = false;
        if (els.status) els.status.textContent = 'Select a puzzle from the directory.';
        render();
        return;
      }
      var rec = resolvePuzzle(maps, num);
      navigateGuide(state, rec);
      if (els.hintText) els.hintText.textContent = '';
      render();
    }
    function load() {
      var url = appEl.getAttribute('data-maps-url') || './maps.json';
      if (els.errorBox) els.errorBox.hidden = true;
      return loadMaps(url).then(function (data) {
        maps = data;
        renderDirectory();
        applyHash();
      }).catch(function (err) {
        maps = null;
        if (els.errorBox) els.errorBox.hidden = false;
        if (els.errorText) els.errorText.textContent = 'Try again or choose a puzzle below.';
        if (els.status) els.status.textContent = 'Could not load puzzle maps.';
        // Directory / Play / download links remain in the static page.
        if (timer) { clearInterval(timer); timer = null; }
      });
    }
    if (els.retry) els.retry.addEventListener('click', function () { load(); });
    if (els.search) els.search.addEventListener('input', applySearch);
    window.addEventListener('hashchange', applyHash);
    window.addEventListener('popstate', applyHash);
    if (els.showBtn) els.showBtn.addEventListener('click', function () { showSolution(state); render(); });
    if (els.hideBtn) els.hideBtn.addEventListener('click', function () { hideSolution(state); render(); });
    if (els.hintBtn) els.hintBtn.addEventListener('click', function () {
      if (state.record) { showHint(state); render(); }
    });
    if (els.backBtn) els.backBtn.addEventListener('click', function () { stepBack(state); render(); });
    if (els.nextBtn) els.nextBtn.addEventListener('click', function () { stepForward(state); render(); });
    if (els.resetBtn) els.resetBtn.addEventListener('click', function () { resetGuide(state); render(); });
    if (els.playBtn) els.playBtn.addEventListener('click', function () { togglePlay(state); render(); });
    if (els.slider) els.slider.addEventListener('input', function () { seekGuide(state, Number(els.slider.value)); render(); });
    if (els.prevPuzzle) els.prevPuzzle.addEventListener('click', function (ev) {
      if (els.prevPuzzle.getAttribute('aria-disabled') === 'true') ev.preventDefault();
    });
    if (els.nextPuzzle) els.nextPuzzle.addEventListener('click', function (ev) {
      if (els.nextPuzzle.getAttribute('aria-disabled') === 'true') ev.preventDefault();
    });
    if (els.moveListEl) els.moveListEl.addEventListener('click', function (ev) {
      var btn = ev.target.closest ? ev.target.closest('[data-step]') : null;
      if (btn) { seekGuide(state, Number(btn.getAttribute('data-step'))); render(); }
    });
    function badgeActivate(ev) {
      var t = ev.target;
      var g = t && t.closest ? t.closest('[data-step]') : null;
      if (!g && t && t.getAttribute && t.getAttribute('data-step')) g = t;
      if (!g) return;
      if (ev.type === 'keydown' && !(ev.key === 'Enter' || ev.key === ' ')) return;
      ev.preventDefault();
      seekGuide(state, Number(g.getAttribute('data-step')));
      render();
    }
    if (els.routeWrap) {
      els.routeWrap.addEventListener('click', badgeActivate);
      els.routeWrap.addEventListener('keydown', badgeActivate);
    }
    load();
  }
})(typeof window !== 'undefined' ? window : (typeof globalThis !== 'undefined' ? globalThis : null));
