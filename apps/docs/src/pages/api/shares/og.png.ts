import type { APIRoute } from 'astro';
import { env } from 'cloudflare:workers';
import { z } from 'zod';
import { readShareRequest } from '../../../lib/share-request';
import { socialImage } from '../../../lib/social-image';

// Only the author sees a draft, so the count they already fetched is used as is.
const draftCount = z.object({ exactTokens: z.int().nonnegative().nullable().catch(null) });

export const POST: APIRoute = async (context) => {
  const draft = await readShareRequest(context, env.SHARE_PREVIEWS);
  if (draft instanceof Response) return draft;
  return socialImage(context.url, { ...draft.input, ...draftCount.parse(draft.body) }, { draft: true });
};
