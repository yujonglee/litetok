import { Buffer } from 'node:buffer';
import { crc32, deflateSync, inflateSync } from 'node:zlib';
import artwork from '../components/SocialCard.tsx?artwork';
import { estimateShare } from './share-estimates';
import type { Share } from './shares';

const { width, height, heroGlyphWidth, heroGlyphHeight, glyphWidth, glyphHeight } = artwork;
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
const heroGlyphs = new Map(Object.entries(artwork.heroGlyphs).map(([char, encoded]) => [char, decode(encoded)]));
const glyphs = new Map(Object.entries(artwork.glyphs).map(([char, encoded]) => [char, decode(encoded)]));

function stampLine(
  pixels: Buffer,
  text: string,
  top: number,
  glyphMap: Map<string, Buffer>,
  cellWidth: number,
  cellHeight: number,
) {
  let left = 80;
  for (const char of text) {
    if (left + cellWidth > width - 80) break;
    const glyph = glyphMap.get(char) ?? glyphMap.get(' ');
    if (glyph) {
      for (let row = 0; row < cellHeight; row++) {
        const start = row * cellWidth;
        pixels.set(glyph.subarray(start, start + cellWidth), (top + row) * stride + left + 1);
      }
    }
    left += cellWidth;
  }
}

function formatDelta(percent: number) {
  if (percent === 0) return 'len/4 matches';
  return percent > 0 ? `len/4 +${percent}% over` : `len/4 ${Math.abs(percent)}% under`;
}

type SocialImageShare = Pick<Share, 'text' | 'model' | 'tokenizer' | 'createdAt'>;

function snapshotData(share: SocialImageShare) {
  const pixels = Buffer.from(background);
  const summary = estimateShare(share);
  const tokenLabel = `~${summary.primary.tokens.toLocaleString('en-US')} ${summary.primary.tokens === 1 ? 'token' : 'tokens'}`;
  const detailLine = `${summary.chars.toLocaleString('en-US')} chars · len/4: ${summary.naiveDiv4.toLocaleString('en-US')}`;
  const metaLine = `${formatDelta(summary.naiveErrorPercent)} · ${share.createdAt.slice(0, 10)}`;

  stampLine(pixels, tokenLabel, 252, heroGlyphs, heroGlyphWidth, heroGlyphHeight);
  stampLine(pixels, summary.primary.name, 396, glyphs, glyphWidth, glyphHeight);
  stampLine(pixels, detailLine, 456, glyphs, glyphWidth, glyphHeight);
  stampLine(pixels, metaLine, 516, glyphs, glyphWidth, glyphHeight);
  return deflateSync(pixels, { level: 1 });
}

export function socialImage(share?: SocialImageShare, cacheControl = 'public, max-age=3600') {
  const data = chunk('IDAT', share ? snapshotData(share) : Buffer.from(artwork.home, 'base64'));
  return new Response(Buffer.concat([prefix, data, end]), {
    headers: { 'Content-Type': 'image/png', 'Cache-Control': cacheControl },
  });
}
