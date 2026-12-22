"use strict";

// Device pack v2. Keep in sync with src/levels.hpp.
const SHAPES=["9x8","10x8","10x9","11x9","12x9","13x10"];
const OTHER="drgas.@>tqw#";
const MAX_LEVELS=250;

class BitWriter {
  constructor() {
    this.bytes = [];
    this.current = 0;
    this.used = 0;
  }
  write(value, bits) {
    for (let i = bits - 1; i >= 0; i--) {
      this.current = (this.current << 1) | ((value >> i) & 1);
      this.used++;
      if (this.used === 8) {
        this.bytes.push(this.current);
        this.current = 0;
        this.used = 0;
      }
    }
  }
  finish() {
    if (this.used !== 0) {
      this.bytes.push((this.current << (8 - this.used)) & 0xff);
      this.current = 0;
      this.used = 0;
    }
    return this.bytes;
  }
}

function encodeRecord(level) {
  const {rows}=level;
  const width=rows[0].length, height=rows.length;
  const energy=level.energy ?? level.limit;
  if (!width || width>255 || height>255 || width*height>900 ||
      !Number.isInteger(energy) || energy<1 || energy>254 || rows.some(r=>r.length!==width))
    throw Error("Invalid device dimensions or energy");
  const writer=new BitWriter();
  for (const c of rows.join("")) {
    if (c==="+") writer.write(0,1);
    else if (c==="o") writer.write(2,2);
    else {
      const id=OTHER.indexOf(c);
      if (id<0) throw Error("Unsupported tile "+c);
      writer.write(3,2);
      writer.write(id<4?id:id+4,id<4?3:4);
    }
  }
  const bytes=writer.finish();
  const shape=SHAPES.indexOf(width+"x"+height);
  const header=shape>=0 && energy<=15 && bytes.length<=255
    ? [bytes.length,(shape<<4)|energy]
    : [0,bytes.length&255,bytes.length>>8,width,height,energy];
  return Buffer.from([...header,...bytes]);
}

function buildPack(levels) {
  if (!levels.length || levels.length>MAX_LEVELS) throw Error("Invalid device level count");
  const pack=Buffer.concat([Buffer.from([0xc2,levels.length]),...levels.map(encodeRecord)]);
  if (pack.length>65535) throw Error("Pack exceeds 16-bit capacity");
  return pack;
}

module.exports={encodeRecord,buildPack,MAX_LEVELS};
