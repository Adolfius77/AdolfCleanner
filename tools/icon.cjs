// Recurso de Windows. Node y resvg solo son necesarios al redibujar la marca.
// Uso desde la raíz del proyecto: node tools/icon.cjs [vista-previa.png]
const fs = require('node:fs');
const path = require('node:path');
const { Resvg } = require('@resvg/resvg-js');

const asset = name => path.resolve(__dirname, '..', 'assets', name);
const svg = fs.readFileSync(asset('adolfcleanner.svg'));
const sizes = [16, 20, 24, 32, 40, 48, 50, 60, 64, 80, 96, 128, 256];

function render(size) {
  return new Resvg(svg, { fitTo: { mode: 'width', value: size } }).render();
}

// El formato DIB guarda filas de abajo arriba y BGRA sin premultiplicar.
// Promediar antes de separar el alfa conserva las curvas en la bandeja.
function dib(n) {
  const factor = 4;
  const width = n * factor;
  const pixels = render(width).pixels;
  const stride = Math.ceil(n / 32) * 4;
  const mask = 40 + n * n * 4;
  const bytes = Buffer.alloc(mask + stride * n);
  bytes.writeUInt32LE(40, 0);
  bytes.writeUInt32LE(n, 4);
  bytes.writeUInt32LE(n * 2, 8);
  bytes.writeUInt16LE(1, 12);
  bytes.writeUInt16LE(32, 14);
  bytes.writeUInt32LE(n * n * 4, 20);
  for (let y = 0; y < n; y++) {
    for (let x = 0; x < n; x++) {
      const sum = [0, 0, 0, 0];
      for (let dy = 0; dy < factor; dy++) {
        for (let dx = 0; dx < factor; dx++) {
          const index = ((y * factor + dy) * width + x * factor + dx) * 4;
          for (let c = 0; c < 4; c++) sum[c] += pixels[index + c];
        }
      }
      const row = n - 1 - y;
      const alpha = Math.round(sum[3] / (factor * factor));
      if (alpha === 0) {
        bytes[mask + row * stride + (x >> 3)] |= 128 >> (x % 8);
        continue;
      }
      const channel = c => Math.min(255, Math.round(255 * sum[c] / sum[3]));
      bytes.set([channel(2), channel(1), channel(0), alpha], 40 + 4 * (row * n + x));
    }
  }
  return bytes;
}

const header = Buffer.alloc(6 + sizes.length * 16);
header.writeUInt16LE(1, 2);
header.writeUInt16LE(sizes.length, 4);
const frames = [];
let offset = header.length;
for (const [i, size] of sizes.entries()) {
  const frame = size >= 64 ? render(size).asPng() : dib(size);
  const start = 6 + i * 16;
  header[start] = header[start + 1] = size === 256 ? 0 : size;
  header.writeUInt16LE(1, start + 4);
  header.writeUInt16LE(32, start + 6);
  header.writeUInt32LE(frame.length, start + 8);
  header.writeUInt32LE(offset, start + 12);
  frames.push(frame);
  offset += frame.length;
}
fs.writeFileSync(asset('pulso.ico'), Buffer.concat([header, ...frames]));
if (process.argv[2]) fs.writeFileSync(process.argv[2], render(1024).asPng());
