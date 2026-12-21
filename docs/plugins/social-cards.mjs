import { readFile } from 'node:fs/promises';
import { deflateSync } from 'node:zlib';
import { render } from '@cf-wasm/og/node';
import { createServer } from 'vite';

const fontPath = import.meta.resolve('@fontsource/bricolage-grotesque/files/bricolage-grotesque-latin-800-normal.woff');

// Rasterizing a font on each cold request exceeds the Worker CPU limit. Compile
// both backgrounds and the share caption alphabets into one indexed palette.
async function artwork({ SocialCard, HeroGlyph, CaptionGlyph }) {
  const font = await readFile(new URL(fontPath));
  const palette = new Map();
  async function raster(element, width, height, filterBytes = 0) {
    const { pixels } = await render(element, {
      width,
      height,
      fonts: [{ name: 'Bricolage Grotesque', data: font, weight: 800 }],
      rasterOptions: { includePixels: true },
    }).asPng();

    // Group antialiased edges by the top five bits of each channel.
    const indices = Buffer.alloc((width + filterBytes) * height);
    for (let i = 0; i < width * height; i++) {
      const r = pixels[4 * i];
      const g = pixels[4 * i + 1];
      const b = pixels[4 * i + 2];
      const key = ((r >> 3) << 10) | ((g >> 3) << 5) | (b >> 3);
      if (!palette.has(key)) palette.set(key, { index: palette.size, rgb: [r, g, b] });
      indices[i + (1 + Math.floor(i / width)) * filterBytes] = palette.get(key).index;
    }
    return deflateSync(indices).toString('base64');
  }

  const width = 1200;
  const height = 630;
  const heroGlyphWidth = 52;
  const heroGlyphHeight = 104;
  const glyphWidth = 22;
  const glyphHeight = 50;
  const home = await raster(SocialCard(false), width, height, 1);
  const shared = await raster(SocialCard(true), width, height, 1);

  const heroGlyphs = {};
  for (const char of new Set('0123456789,~ tokens')) {
    heroGlyphs[char] = await raster(HeroGlyph(char), heroGlyphWidth, heroGlyphHeight);
  }

  const glyphs = {};
  for (const char of new Set('0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ-_./·:%,+() ')) {
    glyphs[char] = await raster(CaptionGlyph(char), glyphWidth, glyphHeight);
  }

  if (palette.size > 256) throw new Error(`Social cards exceed the PNG palette limit (${palette.size})`);
  const colors = [...palette.values()].flatMap(({ rgb }) => rgb);
  return {
    width,
    height,
    home,
    shared,
    heroGlyphWidth,
    heroGlyphHeight,
    heroGlyphs,
    glyphWidth,
    glyphHeight,
    glyphs,
    colors,
  };
}

export function socialCards() {
  return {
    name: 'social-cards',
    enforce: 'pre',
    async load(id) {
      if (!id.endsWith('.tsx?artwork')) return;
      const component = id.split('?')[0];
      this.addWatchFile(component);
      const vite = await createServer({
        configFile: false,
        server: { middlewareMode: true, watch: null, hmr: false, ws: false },
        optimizeDeps: { noDiscovery: true },
      });
      try {
        const module = await vite.environments.ssr.runner.import(component);
        return 'export default ' + JSON.stringify(await artwork(module));
      } finally {
        await vite.close();
      }
    },
  };
}
