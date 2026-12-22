// Pack the saved Lowpoly Modeler camera render for the CHGame visual menu.
// Use the modeler's fast-png dependency via NODE_PATH, or install it locally.
import {createRequire} from 'node:module';
import {readFileSync, writeFileSync} from 'node:fs';
const {decode, encode} = createRequire(import.meta.url)('fast-png');
const source = decode(readFileSync(new URL('cover-render.png', import.meta.url)));
const {width, height, channels, depth} = source;
if (width !== 128 || height !== 128 || channels !== 4 || depth !== 8) {
  throw Error('Expected a 128 × 128 RGBA camera render');
}

// Four fixed menu colors followed by eleven custom colors. Keep separate
// swatches for the small gems and avoid the bootloader rainbow index.
const palette = [
  '000000', 'fff4d6', '808080', 'd62020',
  '0d0823', '292050', '3e5488', 'ac38cc', 'f8a3fc',
  '0b80ae', '63edff', '27d98c', 'ff5655', 'ff7416', 'ffbd1c',
].map(hex => Buffer.from(hex, 'hex'));
const data = Buffer.alloc(width * height * 3);
for (let pixel = 0; pixel < width * height; pixel++) {
  const offset = pixel * channels;
  if (source.data[offset + 3] !== 255) throw Error('Cover must fill the camera');
  let distance = Infinity;
  for (const color of palette) {
    // Quantize without a second dither pass. The modeler already shaded the mesh.
    const red = source.data[offset] - color[0];
    const green = source.data[offset + 1] - color[1];
    const blue = source.data[offset + 2] - color[2];
    const error = red ** 2 + green ** 2 + blue ** 2;
    if (error < distance) {
      distance = error;
      data.set(color, pixel * 3);
    }
  }
}
writeFileSync(new URL('../../docs/cart.png', import.meta.url), encode({width, height, channels: 3, data}));
