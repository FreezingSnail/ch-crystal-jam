// Stable 250-slot completion bitmap for the Coreward catalog.
//
// Bit mapping matches the device save slots:
//   slot i (0..249) is byte floor(i / 8), bit (i % 8), with bit 0 as the least
//   significant bit of that byte (LSB-first within each byte).
// The 64-character hex form lists bytes 0..31 in order, two lowercase hex
// digits per byte. An eight-word form treats the same 32 bytes as eight
// little-endian uint32 values: word k = bytes[4k] | bytes[4k+1] << 8 |
// bytes[4k+2] << 16 | bytes[4k+3] << 24.
(function (root, factory) {
  const api = factory();
  if (typeof module !== "undefined" && module.exports) {
    module.exports = api;
  }
  if (root) root.CorewardCatalogState = api;
})(typeof globalThis !== "undefined" ? globalThis : this, function () {
  "use strict";

  const SLOT_COUNT = 250;
  const BYTE_COUNT = 32;
  const HEX_LENGTH = 64;
  const STORAGE_KEY = "coreward.catalog.slots.v1";
  const EMPTY_HEX = "0".repeat(HEX_LENGTH);

  function assertSlot(slot) {
    if (!Number.isInteger(slot) || slot < 0 || slot >= SLOT_COUNT) {
      throw new Error("Slot must be an integer 0..249");
    }
  }

  function parseHex(hex) {
    if (typeof hex === "string" && hex.length === 32) hex = hex.padEnd(64, "0");
    if (typeof hex !== "string" || !/^[0-9a-fA-F]{64}$/.test(hex)) {
      throw new Error("Expected a 64-character hexadecimal slot bitmap");
    }
    const bytes = new Uint8Array(BYTE_COUNT);
    for (let i = 0; i < BYTE_COUNT; i++) {
      bytes[i] = parseInt(hex.slice(i * 2, i * 2 + 2), 16);
    }
    return bytes;
  }

  function fromWords(words) {
    if (
      !Array.isArray(words) ||
      ![4,8].includes(words.length) ||
      !words.every((word) => Number.isInteger(word))
    ) {
      throw new Error("Expected four or eight uint32 words");
    }
    const bytes = new Uint8Array(BYTE_COUNT);
    for (let k = 0; k < 8; k++) {
      const word = words[k] >>> 0;
      bytes[k * 4] = word & 0xff;
      bytes[k * 4 + 1] = (word >>> 8) & 0xff;
      bytes[k * 4 + 2] = (word >>> 16) & 0xff;
      bytes[k * 4 + 3] = (word >>> 24) & 0xff;
    }
    return bytes;
  }

  function bytesOf(bits) {
    if (bits == null) return new Uint8Array(BYTE_COUNT);
    if (typeof bits === "string") return parseHex(bits);
    if (ArrayBuffer.isView(bits)) {
      if (bits.byteLength < BYTE_COUNT) {
        throw new Error("Bitmap view must contain at least 32 bytes");
      }
      return new Uint8Array(bits.buffer, bits.byteOffset, BYTE_COUNT);
    }
    if (Array.isArray(bits) && [4,8].includes(bits.length)) return fromWords(bits);
    if (Array.isArray(bits) && bits.length === BYTE_COUNT) {
      return Uint8Array.from(bits);
    }
    throw new Error("Unsupported slot bitmap representation");
  }

  function encodeHex(bits) {
    const bytes = bytesOf(bits);
    let out = "";
    for (let i = 0; i < BYTE_COUNT; i++) {
      out += bytes[i].toString(16).padStart(2, "0");
    }
    return out;
  }

  function toWords(bits) {
    const bytes = bytesOf(bits);
    const words = [];
    for (let k = 0; k < 8; k++) {
      const i = k * 4;
      const word =
        (bytes[i] |
          (bytes[i + 1] << 8) |
          (bytes[i + 2] << 16) |
          (bytes[i + 3] << 24)) >>>
        0;
      words.push(word);
    }
    return words;
  }

  function isSolved(bits, slot) {
    assertSlot(slot);
    const bytes = bytesOf(bits);
    return ((bytes[slot >> 3] >> (slot & 7)) & 1) === 1;
  }

  function setSolved(bits, slot, solved = true) {
    assertSlot(slot);
    const want = Boolean(solved);
    const byteIndex = slot >> 3;
    const mask = 1 << (slot & 7);

    if (typeof bits === "string") {
      throw new Error("setSolved requires a mutable bitmap, not a hex string");
    }
    if (ArrayBuffer.isView(bits)) {
      if (bits.byteLength < BYTE_COUNT) {
        throw new Error("Bitmap view must contain at least 32 bytes");
      }
      const bytes = new Uint8Array(
        bits.buffer,
        bits.byteOffset,
        BYTE_COUNT,
      );
      const before = (bytes[byteIndex] & mask) !== 0;
      if (before === want) return false;
      if (want) bytes[byteIndex] |= mask;
      else bytes[byteIndex] &= ~mask;
      return true;
    }
    if (Array.isArray(bits) && bits.length === BYTE_COUNT) {
      const before = (bits[byteIndex] & mask) !== 0;
      if (before === want) return false;
      if (want) bits[byteIndex] |= mask;
      else bits[byteIndex] &= ~mask;
      return true;
    }
    if (Array.isArray(bits) && [4,8].includes(bits.length)) {
      if(bits.length===4 && slot>=128) throw new Error("High slots require eight words");
      const wordIndex = slot >> 5;
      const wordMask = 1 << (slot & 31);
      const word = bits[wordIndex] >>> 0;
      const before = (word & wordMask) !== 0;
      if (before === want) return false;
      bits[wordIndex] = (want ? word | wordMask : word & ~wordMask) >>> 0;
      return true;
    }
    throw new Error("setSolved requires a mutable bitmap");
  }

  function collectionDone(bits, levels) {
    if (!Array.isArray(levels)) throw new Error("Expected a level list");
    let count = 0;
    for (const level of levels) {
      if (level == null) continue;
      const slot = typeof level === "number" ? level : level.slot;
      if (isSolved(bits, slot)) count++;
    }
    return count;
  }

  function collectionComplete(bits, levels) {
    return collectionDone(bits, levels) === levels.length;
  }

  function nextUnsolved(bits, levels, fromSlot) {
    if (!Array.isArray(levels) || levels.length === 0) return null;
    let start = 0;
    if (Number.isInteger(fromSlot)) {
      const index = levels.findIndex(
        (level) =>
          (typeof level === "number" ? level : level.slot) === fromSlot,
      );
      if (index >= 0) start = index;
    }
    for (let offset = 0; offset < levels.length; offset++) {
      const level = levels[(start + offset) % levels.length];
      const slot = typeof level === "number" ? level : level.slot;
      if (!isSolved(bits, slot)) return level;
    }
    return null;
  }

  return {
    SLOT_COUNT,
    BYTE_COUNT,
    HEX_LENGTH,
    STORAGE_KEY,
    EMPTY: EMPTY_HEX,
    parse: parseHex,
    parseHex,
    decode: parseHex,
    decodeHex: parseHex,
    encode: encodeHex,
    encodeHex,
    fromWords,
    toWords,
    decodeWords: (hex) => toWords(parseHex(hex)),
    encodeWords: (words) => encodeHex(fromWords(words)),
    wordsToHex: (words) => encodeHex(fromWords(words)),
    hexToWords: (hex) => toWords(parseHex(hex)),
    isSolved,
    setSolved,
    collectionDone,
    collectionComplete,
    nextUnsolved,
  };
});
