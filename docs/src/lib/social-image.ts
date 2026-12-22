import { Buffer } from 'node:buffer';
import { ImageResponse } from '@cf-wasm/og/workerd';
import fontUrl from '@fontsource/bricolage-grotesque/files/bricolage-grotesque-latin-800-normal.woff?inline';
import { createElement } from 'react';
import { SocialCard, type SocialCardShare } from '../components/SocialCard';
import { countExactTokens } from './exact-tokens';
import { estimateShare } from './share-estimates';
import type { Share } from './shares';

const font = Buffer.from(fontUrl.slice(fontUrl.indexOf(',') + 1), 'base64');

const EXCERPT_CHARACTERS = 240;

type SocialImageShare = Pick<Share, 'text' | 'model' | 'tokenizer' | 'createdAt'>;

function excerpt(text: string) {
  const collapsed = text.slice(0, 1000).replace(/\s+/g, ' ').trim();
  const characters = Array.from(collapsed);
  const cut = characters.length > EXCERPT_CHARACTERS || text.length > 1000;
  return `${characters.slice(0, EXCERPT_CHARACTERS).join('')}${cut ? '…' : ''}`;
}

async function cardShare(share: SocialImageShare): Promise<SocialCardShare> {
  const { chars, primary, naiveDiv4 } = estimateShare(share);
  return {
    excerpt: excerpt(share.text),
    chars,
    model: primary.name,
    naive: naiveDiv4,
    estimate: primary.tokens,
    exact: await countExactTokens(share),
  };
}

export async function socialImage(share?: SocialImageShare, cacheControl = 'public, max-age=3600') {
  return ImageResponse.async(createElement(SocialCard, { share: share && (await cardShare(share)) }), {
    width: 1200,
    height: 630,
    fonts: [{ name: 'Bricolage Grotesque', data: font, weight: 800 }],
    headers: { 'Cache-Control': cacheControl },
  });
}
