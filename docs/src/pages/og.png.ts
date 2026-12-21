import type { APIRoute } from 'astro';
import { socialImage } from '../lib/social-image';

export const GET: APIRoute = ({ cache }) => {
  cache.set({ maxAge: 86400 });
  return socialImage();
};
