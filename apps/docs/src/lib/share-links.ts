import { z } from 'zod';

export const shareId = z.uuidv4().toLowerCase();

export function notebookUrl(base: URL, id: string) {
  const url = new URL(base);
  url.searchParams.set('state', id);
  url.hash = 'try';
  return url;
}

export function shareImageUrl(base: URL, id: string) {
  return new URL(`s/${id}/og.png`, base);
}
