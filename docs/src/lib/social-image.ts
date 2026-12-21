import type { Share } from './shares';
import { ImageResponse } from '@cf-wasm/og/workerd';
import heading from '@fontsource/bricolage-grotesque/files/bricolage-grotesque-latin-800-normal.woff?inline';
import { SocialCard } from '../components/SocialCard';

const font = Uint8Array.fromBase64(heading.split(',')[1]!).buffer;

export function socialImage(share?: Share) {
  return ImageResponse.async(SocialCard(share), {
    width: 1200,
    height: 630,
    fonts: [{ name: 'Bricolage Grotesque', data: font, weight: 800 }],
    headers: { 'Cache-Control': 'public, max-age=3600' },
  });
}
