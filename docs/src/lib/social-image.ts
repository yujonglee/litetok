import { Buffer } from 'node:buffer';
import { crc32, deflateSync, inflateSync } from 'node:zlib';
import artwork from '../components/SocialCard.tsx?artwork';
import type { Share } from './shares';

const { width, height, glyphWidth, glyphHeight } = artwork;
const stride = width + 1; // Each indexed PNG row starts with filter byte 0 (none).

function chunk(type: string, data: Uint8Array) {
  const bytes = Buffer.alloc(data.length + 12);
  bytes.writeUInt32BE(data.length, 0);
  bytes.write(type, 4);
  bytes.set(data, 8);
  bytes.writeUInt32BE(crc32(bytes.subarray(4, -4)), bytes.length - 4);
  return bytes;
}

const header = Buffer.alloc(13);
header.writeUInt32BE(width, 0);
header.writeUInt32BE(height, 4);
header[8] = 8; // bit depth
header[9] = 3; // palette
const prefix = Buffer.concat([
  Buffer.from('89504e470d0a1a0a', 'hex'),
  chunk('IHDR', header),
  chunk('PLTE', Buffer.from(artwork.colors)),
]);
const end = chunk('IEND', Buffer.alloc(0));

function decode(encoded: string) {
  return inflateSync(Buffer.from(encoded, 'base64'));
}

const background = decode(artwork.shared);
const glyphs = new Map(Object.entries(artwork.glyphs).map(([char, encoded]) => [char, decode(encoded)]));

function caption(pixels: Buffer, share: Share) {
  const count = Object.keys(share.cells).length;
  const text = `${count} cells · ${share.id.slice(0, 8)} · ${share.createdAt.slice(0, 10)}`;
  let left = 80;
  for (const char of text) {
    const glyph = glyphs.get(char)!;
    for (let row = 0; row < glyphHeight; row++) {
      const start = row * glyphWidth;
      pixels.set(glyph.subarray(start, start + glyphWidth), (493 + row) * stride + left + 1);
    }
    left += glyphWidth;
  }
}

function snapshotData(share: Share) {
  const pixels = Buffer.from(background);
  caption(pixels, share);
  return deflateSync(pixels, { level: 1 });
}

export function socialImage(share?: Share) {
  const data = chunk('IDAT', share ? snapshotData(share) : Buffer.from(artwork.home, 'base64'));
  return new Response(Buffer.concat([prefix, data, end]), {
    headers: { 'Content-Type': 'image/png', 'Cache-Control': 'public, max-age=3600' },
  });
}
