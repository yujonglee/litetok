import type { APIRoute } from 'astro';
import { ImageResponse } from '@cf-wasm/og/workerd';
import heading from '@fontsource/bricolage-grotesque/files/bricolage-grotesque-latin-800-normal.woff?inline';
import { SocialCard } from '../components/SocialCard';

const font = Uint8Array.fromBase64(heading.split(',')[1]!).buffer;

export const GET: APIRoute = ({ cache }) => {
  cache.set({ maxAge: 86400 });
  return ImageResponse.async(SocialCard(), {
    width: 1200,
    height: 630,
    fonts: [{ name: 'Bricolage Grotesque', data: font, weight: 800 }],
    headers: { 'Cache-Control': 'public, max-age=3600' },
  });
};
