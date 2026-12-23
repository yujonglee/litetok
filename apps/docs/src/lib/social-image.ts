import { Buffer } from 'node:buffer';
import { ImageResponse } from '@cf-wasm/og/workerd';
import excerptFontUrl from '@fontsource/bricolage-grotesque/files/bricolage-grotesque-latin-600-normal.woff?inline';
import fontUrl from '@fontsource/bricolage-grotesque/files/bricolage-grotesque-latin-800-normal.woff?inline';
import { createElement } from 'react';
import { SocialCard, type SocialCardShare } from '../components/SocialCard';
import { estimateShare } from './share-estimates';
import { socialFonts } from './social-fonts';
import type { Share } from './shares';

const font = Buffer.from(fontUrl.slice(fontUrl.indexOf(',') + 1), 'base64');
const excerptFont = Buffer.from(excerptFontUrl.slice(excerptFontUrl.indexOf(',') + 1), 'base64');

const EXCERPT_CHARACTERS = 240;

type SocialImageShare = Pick<Share, 'text' | 'model' | 'tokenizer' | 'exactTokens'> & { estimatedTokens?: number };

function excerpt(text: string) {
  const collapsed = text.slice(0, 1000).replace(/\s+/g, ' ').trim();
  const characters = Array.from(collapsed);
  const cut = characters.length > EXCERPT_CHARACTERS || text.length > 1000;
  return `${characters.slice(0, EXCERPT_CHARACTERS).join('')}${cut ? '…' : ''}`;
}

function cardShare(share: SocialImageShare): SocialCardShare {
  const { chars, tokens, naive } = estimateShare(share);
  return {
    excerpt: excerpt(share.text),
    chars,
    model: share.model,
    naive,
    estimate: share.estimatedTokens ?? tokens,
    exact: share.exactTokens,
  };
}

// Twemoji's gendered Claus and levitating-person sequences lack Noto ligatures. Supply these
// explicitly because Satori skips the missing-font callback when it has cached the individual glyphs.
const legacyEmoji = /[👨👩]\p{Emoji_Modifier}?\u200d🎄|🕴(?:\p{Emoji_Modifier}|\ufe0f)\u200d[♀♂]\ufe0f/gu;

async function publicEmojiImages(text: string) {
  const images: Record<string, string> = {};
  const sequences = new Set(text.match(legacyEmoji));
  await Promise.allSettled(
    Array.from(sequences, async (sequence) => {
      const code = Array.from(sequence, (character) => character.codePointAt(0)!.toString(16)).join('-');
      const url = `https://cdn.jsdelivr.net/gh/twitter/twemoji@14.0.2/assets/svg/${code}.svg`;
      const response = await fetch(url, { signal: AbortSignal.timeout(2000) });
      if (response.ok)
        images[sequence] = `data:image/svg+xml;base64,${Buffer.from(await response.arrayBuffer()).toString('base64')}`;
    }),
  );
  return images;
}

/** Drafts are not public yet, so their characters must not reach the third-party font and emoji hosts. */
export async function socialImage(url: URL, share?: SocialImageShare, { draft = false } = {}) {
  const fonts = socialFonts(url, draft);
  const card = share && cardShare(share);
  const response = await ImageResponse.async(createElement(SocialCard, { share: card }), {
    width: 1200,
    height: 630,
    fonts: [
      { name: 'Bricolage Grotesque', data: font, weight: 800 },
      { name: 'Bricolage Grotesque', data: excerptFont, weight: 600 },
    ],
    loadAdditionalAsset: fonts.loadAdditionalAsset,
    satoriOptions: { graphemeImages: card && !draft ? await publicEmojiImages(card.excerpt) : {} },
    headers: { 'Cache-Control': draft ? 'no-store' : 'public, max-age=3600' },
  });
  if (fonts.missingGlyphs() || (draft && card?.excerpt.match(legacyEmoji)))
    response.headers.set('X-Missing-Glyphs', '1');
  return response;
}
