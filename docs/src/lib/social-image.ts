import { Buffer } from 'node:buffer';
import { ImageResponse } from '@cf-wasm/og/workerd';
import fontUrl from '@fontsource/bricolage-grotesque/files/bricolage-grotesque-latin-800-normal.woff?inline';
import { createElement } from 'react';
import { SocialCard, type SocialCardShare } from '../components/SocialCard';
import { estimateShare } from './share-estimates';
import type { Share } from './shares';

const font = Buffer.from(fontUrl.slice(fontUrl.indexOf(',') + 1), 'base64');

function formatDelta(percent: number) {
  if (percent === 0) return 'len/4 matches';
  return percent > 0 ? `len/4 +${percent}% over` : `len/4 ${Math.abs(percent)}% under`;
}

type SocialImageShare = Pick<Share, 'text' | 'model' | 'tokenizer' | 'createdAt'>;

function cardShare(share: SocialImageShare): SocialCardShare {
  const { primary, chars, naiveDiv4, naiveErrorPercent } = estimateShare(share);
  return {
    tokens: `~${primary.tokens.toLocaleString('en-US')} ${primary.tokens === 1 ? 'token' : 'tokens'}`,
    name: primary.name,
    detail: `${chars.toLocaleString('en-US')} chars · len/4: ${naiveDiv4.toLocaleString('en-US')}`,
    meta: `${formatDelta(naiveErrorPercent)} · ${share.createdAt.slice(0, 10)}`,
  };
}

export function socialImage(share?: SocialImageShare, cacheControl = 'public, max-age=3600') {
  return ImageResponse.async(createElement(SocialCard, { share: share && cardShare(share) }), {
    width: 1200,
    height: 630,
    fonts: [{ name: 'Bricolage Grotesque', data: font, weight: 800 }],
    headers: { 'Cache-Control': cacheControl },
  });
}
