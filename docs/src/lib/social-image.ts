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

/** The card compares against the exact count. Without one, the site card is used instead. */
async function cardShare(share: SocialImageShare): Promise<SocialCardShare | undefined> {
  const exact = await countExactTokens(share);
  if (exact === undefined) return undefined;
  const { chars, primary, naiveDiv4 } = estimateShare(share);
  return {
    excerpt: excerpt(share.text),
    chars,
    model: primary.name,
    naive: naiveDiv4,
    estimate: primary.tokens,
    exact,
  };
}

/** Drafts are not public yet, so their characters must not reach the third-party font and emoji hosts. */
export async function socialImage(share?: SocialImageShare, { draft = false } = {}) {
  return ImageResponse.async(createElement(SocialCard, { share: share && (await cardShare(share)) }), {
    width: 1200,
    height: 630,
    fonts: [{ name: 'Bricolage Grotesque', data: font, weight: 800 }],
    loadAdditionalAsset: draft ? () => [] : undefined,
    headers: { 'Cache-Control': draft ? 'no-store' : 'public, max-age=3600' },
  });
}
