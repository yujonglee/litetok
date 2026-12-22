import { env } from 'cloudflare:workers';
import joinedEmoji from '@fontsource/noto-emoji/files/noto-emoji-emoji-700-normal.woff?url';
import emoji from '@fontsource/noto-emoji/unicode.json';
import arabic from '@fontsource/noto-sans-arabic/unicode.json';
import japanese from '@fontsource/noto-sans-jp/unicode.json';
import korean from '@fontsource/noto-sans-kr/unicode.json';
import chinese from '@fontsource/noto-sans-sc/unicode.json';

// Only load the WOFF subsets needed by the card. Satori cannot decode WOFF2.
const assets = import.meta.glob<string>(
  '../../node_modules/@fontsource/noto-*/files/noto-*-{[0-9]*,arabic,cyrillic,latin-ext,vietnamese}-700-normal.woff',
  { eager: true, query: '?url&no-inline', import: 'default' },
);

// Prefer emoji and script-specific subsets over the overlapping CJK symbol ranges.
const families = {
  'noto-emoji': emoji,
  'noto-sans-arabic': arabic,
  'noto-sans-jp': japanese,
  'noto-sans-kr': korean,
  'noto-sans-sc': chinese,
};

function indexSubsets() {
  const index = new Map<number, string>();
  for (const [family, subsets] of Object.entries(families)) {
    for (const [subset, ranges] of Object.entries(subsets)) {
      const name = family + '-' + subset.replaceAll('[', '').replaceAll(']', '');
      const path = assets[`../../node_modules/@fontsource/${family}/files/${name}-700-normal.woff`];
      if (!path) continue;
      for (const range of ranges.split(',')) {
        const [start, end = start] = range.slice(2).split('-');
        const last = Number.parseInt(end!, 16);
        for (let code = Number.parseInt(start!, 16); code <= last; code++) {
          if (!index.has(code)) index.set(code, path);
        }
      }
    }
  }
  return index;
}

let subsets: Map<number, string> | undefined;
// Bound Worker subrequests and font parsing even for excerpts spanning many Unicode blocks.
const MAX_SUBSETS = 32;

async function readFont(path: string, url: URL) {
  const asset = new URL(path, url);
  const response = import.meta.env.DEV ? await fetch(asset) : await env.ASSETS.fetch(asset);
  if (!response.ok) throw new Error(`Missing social card font: ${path}`);
  return { name: path, data: await response.arrayBuffer(), weight: 700 as const };
}

/** Draft text stays on our origin, even when the bundled Latin font lacks a glyph. */
export function socialFonts(url: URL, draft: boolean) {
  const requested = new Set<string>();
  let incomplete = false;
  async function loadAdditionalAsset(language: string, segment: string) {
    // The parts of a joined emoji can map to different subsets. Keep its ligature in one font.
    const joined = language === 'emoji' && segment.includes('\u200d');
    subsets ??= indexSubsets();
    const paths = new Set<string>();
    for (const character of segment) {
      if (character === '\u200d' || character === '\ufe0f') continue;
      const path = joined ? joinedEmoji : subsets.get(character.codePointAt(0)!);
      if (path && (requested.has(path) || paths.has(path))) continue;
      if (!path || requested.size + paths.size >= MAX_SUBSETS) {
        // Only public shares may use the renderer's remote font fallback.
        if (!draft) return undefined;
        incomplete = true;
        continue;
      }
      paths.add(path);
    }
    for (const path of paths) requested.add(path);
    const fonts = await Promise.allSettled(Array.from(paths, (path) => readFont(path, url)));
    if (fonts.some((font) => font.status === 'rejected')) {
      if (!draft) return undefined;
      incomplete = true;
    }
    return fonts.flatMap((font) => (font.status === 'fulfilled' ? [font.value] : []));
  }
  return { loadAdditionalAsset, missingGlyphs: () => incomplete };
}
