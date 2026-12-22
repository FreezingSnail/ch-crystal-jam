'use strict';
(function (root) {
  var CELL = 24;
  var TIERS = [
    { name: 'Tutorial', title: 'Tutorial', startSlot: 0, start: 1, end: 8, count: 8 },
    { name: 'Medium', title: 'Medium', startSlot: 8, start: 9, end: 26, count: 18 },
    { name: 'Expert', title: 'Expert', startSlot: 26, start: 27, end: 49, count: 23 },
    { name: 'Super Expert', title: 'Super Expert', startSlot: 49, start: 50, end: 250, count: 201 }
  ];
  var PALETTE = ['#000', '#fff', '#112', '#234', '#852', '#B75', '#778', '#BBC', '#435', '#657', '#311', '#FD2', '#28F', '#E23', '#1D6', '#B4F'];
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
  function faceColor(ch) {
    var idx = ch >= 'A' && ch <= 'F' ? ch.charCodeAt(0) - 'A'.charCodeAt(0) + 10 : parseInt(ch, 16);
    return PALETTE[idx] || '#fff';
  }
  function tileMarkup(tile, index, x, y, opts) {
    opts = opts || {};
    var info = TILE_BY_SYMBOL[tile] || { name: 'Tunnel', shape: 'rect' };
    var cx = x + CELL / 2, cy = y + CELL / 2;
    var cls = 'tile tile-' + info.name.toLowerCase().replace(/[^a-z0-9]+/g, '-') + ' tile-shape-' + info.shape;
    var openAttr = '';
    var inner = '';
    var half = CELL / 2;
    if (tile === '@') {
      inner = '<rect x="' + (cx - 8) + '" y="' + (cy - 8) + '" width="16" height="16" fill="#FD2" stroke="#000" stroke-width="1"/>' +
        '<rect x="' + (cx - 8) + '" y="' + (cy - 8) + '" width="16" height="4" fill="#1D6"/>' +
        '<rect x="' + (cx - 5) + '" y="' + (cy - 3) + '" width="10" height="6" fill="#000"/>' +
        '<polygon points="' + (cx + 8) + ',' + cy + ' ' + (cx + 12) + ',' + (cy - 3) + ' ' + (cx + 12) + ',' + (cy + 3) + '" fill="#fff"/>';
      cls += ' tile-rig';
    } else if (tile === '>') {
      var open = !!opts.exitOpen;
      var col = open ? '#1D6' : '#28F';
      cls += open ? ' exit-open' : ' exit-closed';
      inner = '<rect x="' + x + '" y="' + y + '" width="' + CELL + '" height="' + CELL + '" fill="#112"/>' +
        '<polyline points="' + (x + 2) + ',' + (y + 7) + ' ' + (x + 2) + ',' + (y + 2) + ' ' + (x + 7) + ',' + (y + 2) + '" fill="none" stroke="' + col + '" stroke-width="2"/>' +
        '<polyline points="' + (x + CELL - 7) + ',' + (y + 2) + ' ' + (x + CELL - 2) + ',' + (y + 2) + ' ' + (x + CELL - 2) + ',' + (y + 7) + '" fill="none" stroke="' + col + '" stroke-width="2"/>' +
        '<polyline points="' + (x + 2) + ',' + (y + CELL - 7) + ' ' + (x + 2) + ',' + (y + CELL - 2) + ' ' + (x + 7) + ',' + (y + CELL - 2) + '" fill="none" stroke="' + col + '" stroke-width="2"/>' +
        '<polyline points="' + (x + CELL - 7) + ',' + (y + CELL - 2) + ' ' + (x + CELL - 2) + ',' + (y + CELL - 2) + ' ' + (x + CELL - 2) + ',' + (y + CELL - 7) + '" fill="none" stroke="' + col + '" stroke-width="2"/>' +
        '<polygon points="' + (cx - 6) + ',' + (cy - 7) + ' ' + (cx + 3) + ',' + cy + ' ' + (cx - 6) + ',' + (cy + 7) + '" fill="none" stroke="' + col + '" stroke-width="2"/>';
    } else if (tile === '.' || tile === '') {
      inner = '<rect x="' + x + '" y="' + y + '" width="' + CELL + '" height="' + CELL + '" fill="#112"/><rect x="' + (x + 3) + '" y="' + (y + 3) + '" width="' + (CELL - 6) + '" height="' + (CELL - 6) + '" fill="#234"/>';
    } else if (tile === '#') {
      inner = '<rect x="' + x + '" y="' + y + '" width="' + CELL + '" height="' + CELL + '" fill="#311"/>' +
        '<rect x="' + (x + 4) + '" y="' + (y + 2) + '" width="3" height="' + (CELL - 4) + '" fill="#000"/>' +
        '<rect x="' + (x + 11) + '" y="' + (y + 2) + '" width="3" height="' + (CELL - 4) + '" fill="#000"/>' +
        '<rect x="' + (x + 18) + '" y="' + (y + 2) + '" width="3" height="' + (CELL - 4) + '" fill="#000"/>';
    } else if (tile === 'd') {
      inner = '<rect x="' + x + '" y="' + y + '" width="' + CELL + '" height="' + CELL + '" fill="#852"/>' +
        '<rect x="' + x + '" y="' + y + '" width="' + CELL + '" height="3" fill="#B75"/>' +
        '<circle cx="' + (x + 6 + (index % 5)) + '" cy="' + (y + 14) + '" r="2" fill="#B75"/>' +
        '<circle cx="' + (x + 16) + '" cy="' + (y + 8 + (index % 4)) + '" r="2" fill="#fff"/>';
    } else if (tile === 'o') {
      inner = '<rect x="' + (x + 1) + '" y="' + (y + 1) + '" width="' + (CELL - 2) + '" height="' + (CELL - 2) + '" fill="#778"/>' +
        '<rect x="' + (x + 2) + '" y="' + (y + 1) + '" width="' + (CELL - 4) + '" height="2" fill="#28F"/>' +
        '<line x1="' + (x + 4) + '" y1="' + (y + 15) + '" x2="' + (x + 10) + '" y2="' + (y + 9) + '" stroke="#112" stroke-width="2"/>' +
        '<line x1="' + (x + 12) + '" y1="' + (y + 18) + '" x2="' + (x + 19) + '" y2="' + (y + 12) + '" stroke="#112" stroke-width="2"/>';
    } else if (tile === '+') {
      inner = '<rect x="' + (x + 1) + '" y="' + (y + 1) + '" width="' + (CELL - 2) + '" height="' + (CELL - 2) + '" fill="#435"/>' +
        '<line x1="' + (x + 3) + '" y1="' + (y + 16) + '" x2="' + (x + 15) + '" y2="' + (y + 4) + '" stroke="#BBC" stroke-width="2"/>' +
        '<line x1="' + (x + 5) + '" y1="' + (y + 20) + '" x2="' + (x + 20) + '" y2="' + (y + 5) + '" stroke="#657" stroke-width="2"/>' +
        '<line x1="' + (x + 3) + '" y1="' + (y + 20) + '" x2="' + (x + 20) + '" y2="' + (y + 3) + '" stroke="#657" stroke-width="1"/>';
    } else if (tile === 's') {
      inner = '<rect x="' + x + '" y="' + y + '" width="' + CELL + '" height="' + CELL + '" fill="#112"/>' +
        '<polygon points="' + cx + ',' + (cy - 10) + ' ' + (cx + 8) + ',' + cy + ' ' + cx + ',' + (cy + 10) + ' ' + (cx - 8) + ',' + cy + '" fill="#28F" stroke="#BBC" stroke-width="1"/>' +
        '<polygon points="' + cx + ',' + (cy - 10) + ' ' + (cx + 8) + ',' + cy + ' ' + cx + ',' + cy + '" fill="#BBC"/>' +
        '<circle cx="' + (cx - 3) + '" cy="' + (cy - 4) + '" r="1" fill="#fff"/>';
    } else if (tile === 'r') {
      inner = '<rect x="' + x + '" y="' + y + '" width="' + CELL + '" height="' + CELL + '" fill="#112"/>' +
        '<circle cx="' + cx + '" cy="' + cy + '" r="9" fill="#E23"/>' +
        '<circle cx="' + cx + '" cy="' + cy + '" r="6" fill="#BBC"/>' +
        '<circle cx="' + (cx - 3) + '" cy="' + (cy - 3) + '" r="1.5" fill="#fff"/>';
    } else if (tile === 'g') {
      inner = '<rect x="' + x + '" y="' + y + '" width="' + CELL + '" height="' + CELL + '" fill="#112"/>' +
        '<rect x="' + (cx - 8) + '" y="' + (cy - 8) + '" width="16" height="16" fill="#1D6"/>' +
        '<rect x="' + (cx - 4) + '" y="' + (cy - 4) + '" width="8" height="8" fill="#fff"/>' +
        '<circle cx="' + (cx - 5) + '" cy="' + (cy - 5) + '" r="1" fill="#fff"/>';
    } else if (FACES[tile]) {
      var face = FACES[tile], cellW = CELL / 11;
      var parts = '<rect x="' + x + '" y="' + y + '" width="' + CELL + '" height="' + CELL + '" fill="#112"/>';
      for (var r = 0; r < 11; r++) {
        var runStart = -1, runCh = null;
        for (var c = 0; c <= 11; c++) {
          var ch = c < 11 ? face[r].charAt(c) : '.';
          if (ch !== runCh) {
            if (runCh !== null && runCh !== '.') {
              parts += '<rect x="' + (x + runStart * cellW) + '" y="' + (y + r * cellW) + '" width="' + ((c - runStart) * cellW) + '" height="' + cellW + '" fill="' + faceColor(runCh) + '"/>';
            }
            runStart = c; runCh = ch;
          }
        }
      }
      // Distinct outline silhouette per crystal (shape as well as colour).
      var outlineColor = tile === 'a' ? '#B4F' : tile === 't' ? '#FD2' : tile === 'q' ? '#E23' : '#28F';
      if (tile === 'a') parts += '<polygon points="' + cx + ',' + (y + 1) + ' ' + (x + CELL - 2) + ',' + (cy + 2) + ' ' + (x + CELL - 5) + ',' + (y + CELL - 1) + ' ' + cx + ',' + (y + CELL - 4) + ' ' + (x + 3) + ',' + (y + CELL - 1) + ' ' + (x + 2) + ',' + (cy + 2) + '" fill="none" stroke="' + outlineColor + '" stroke-width="1"/>';
      else if (tile === 't') parts += '<polygon points="' + cx + ',' + (y + 1) + ' ' + (x + CELL - 3) + ',' + (y + 5) + ' ' + (x + CELL - 4) + ',' + (y + CELL - 2) + ' ' + (x + 4) + ',' + (y + CELL - 2) + ' ' + (x + 3) + ',' + (y + 5) + '" fill="none" stroke="' + outlineColor + '" stroke-width="1"/>';
      else if (tile === 'q') parts += '<polygon points="' + (x + 2) + ',' + (y + 2) + ' ' + (x + CELL - 2) + ',' + (y + 2) + ' ' + (x + CELL - 2) + ',' + (y + CELL - 2) + ' ' + (x + 2) + ',' + (y + CELL - 2) + '" fill="none" stroke="' + outlineColor + '" stroke-width="1"/>';
      else parts += '<polygon points="' + (x + 2) + ',' + (y + 1) + ' ' + (x + CELL - 2) + ',' + (y + 1) + ' ' + (x + CELL - 5) + ',' + (y + CELL - 1) + ' ' + (x + 5) + ',' + (y + CELL - 1) + '" fill="none" stroke="' + outlineColor + '" stroke-width="1"/>';
      inner = parts;
    } else {
      inner = '<rect x="' + x + '" y="' + y + '" width="' + CELL + '" height="' + CELL + '" fill="#112"/>';
    }
    var tileAttr = tile === '>' ? '>' : escapeHtml(tile);
    return '<g class="' + cls + '" data-tile="' + tileAttr + '" data-shape="' + escapeHtml(info.shape) + '" data-cell="' + index + '">' + inner + '</g>';
  }
  function rigMarkup(record, state) {
    var g = cellGeometry(record, state.pos);
    var cx = g.cx, cy = g.cy;
    return '<g class="rig rig-marker" data-shape="rig" data-tile="@" data-cell="' + state.pos + '">' +
      '<rect x="' + (cx - 9) + '" y="' + (cy - 9) + '" width="18" height="18" fill="#FD2" stroke="#000" stroke-width="2"/>' +
      '<rect x="' + (cx - 9) + '" y="' + (cy - 9) + '" width="18" height="5" fill="#1D6"/>' +
      '<rect x="' + (cx - 6) + '" y="' + (cy - 3) + '" width="12" height="7" fill="#000"/>' +
      '<rect x="' + (cx - 4) + '" y="' + (cy - 2) + '" width="8" height="3" fill="#657"/>' +
      '<circle cx="' + (cx - 3) + '" cy="' + (cy - 1) + '" r="1" fill="#fff"/>' +
      '<polygon points="' + (cx + 9) + ',' + cy + ' ' + (cx + 13) + ',' + (cy - 4) + ' ' + (cx + 13) + ',' + (cy + 4) + '" fill="#fff" stroke="#28F"/>' +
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
      '<defs><marker id="route-arrow" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="5" markerHeight="5" orient="auto-start-reverse"><path d="M 0 0 L 10 5 L 0 10 z" fill="context-stroke"/></marker></defs>' +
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
      step: 0, revealed: false, playing: false
    };
  }
  function createGuide(record) { return createGuideState(record); }
  function navigateGuide(state, record) {
    state.record = record || null;
    state.number = record ? record.slot + 1 : null;
    state.step = 0; state.revealed = false; state.playing = false;
    return state;
  }
  function selectPuzzle(state, record) { return navigateGuide(state, record); }
  function showSolution(state) { state.revealed = true; state.step = 0; state.playing = false; return state; }
  function showFullSolution(state) { return showSolution(state); }
  function hideSolution(state) { state.playing = false; state.step = 0; state.revealed = false; return state; }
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
    showSolution: showSolution, showFullSolution: showFullSolution,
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
        els.slider.disabled = !state.revealed;
      }
      if (els.output) els.output.textContent = 'Step ' + state.step + ' of ' + rec.route.length;
      if (els.status) els.status.textContent = guideStatusText(state);
      if (els.playBtn) els.playBtn.textContent = state.playing ? 'Pause' : 'Play';
      [els.backBtn, els.nextBtn, els.playBtn, els.resetBtn].forEach(function (b) { if (b) b.disabled = !state.revealed; });
      if (els.backBtn) els.backBtn.disabled = !state.revealed || state.step <= 0;
      if (els.nextBtn) els.nextBtn.disabled = !state.revealed || state.step >= rec.route.length;
      if (els.hideBtn) els.hideBtn.disabled = !state.revealed;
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
        if (els.errorText) els.errorText.textContent = 'Could not load puzzle maps. The directory and download links remain available. Please retry.';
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
    if (els.hideBtn) els.hideBtn.addEventListener('click', function () { hideSolution(state); if (els.hintText) els.hintText.textContent = ''; render(); });
    if (els.hintBtn) els.hintBtn.addEventListener('click', function () {
      if (state.record && els.hintText) els.hintText.textContent = hintFor(state.record, state.step).text;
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
