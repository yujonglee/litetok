import type { APIRoute } from 'astro';
import { env } from 'cloudflare:workers';
import { shares } from '../../lib/share-store';
import { snapshotFrom } from '../../lib/shares';
import fences from '../index.mdx?fences';

const defaults: Record<string, string> = {};
for (const fence of fences.values()) {
  if (fence.kind === 'static') continue;
  const { id } = fence.props;
  if (!id || Object.hasOwn(defaults, id)) throw new Error('Runnable fences need unique IDs');
  defaults[id] = fence.props.code;
}

// The static GitHub Pages mirror submits its snapshots to the Worker too.
const pagesOrigin = new URL(__NOTEBOOK_PROJECT__.pagesUrl).origin;
const headers = {
  'Access-Control-Allow-Origin': pagesOrigin,
  'Access-Control-Allow-Methods': 'POST',
  'Access-Control-Allow-Headers': 'Content-Type',
  'Cache-Control': 'no-store',
};

export const OPTIONS: APIRoute = () => new Response(null, { status: 204, headers });

export const POST: APIRoute = async ({ request, url, clientAddress }) => {
  const origin = request.headers.get('Origin');
  if (origin && origin !== url.origin && origin !== pagesOrigin) return new Response(null, { status: 403 });
  if (request.headers.get('Content-Type')?.split(';')[0] !== 'application/json') {
    return new Response(null, { status: 415, headers });
  }
  const length = request.headers.get('Content-Length');
  if (!length || Number(length) > 65536) return new Response(null, { status: 413, headers });
  const { success } = await env.SHARE_WRITES.limit({ key: clientAddress });
  if (!success) return new Response(null, { status: 429, headers });

  const snapshot = snapshotFrom(await request.json().catch(() => null), defaults);
  if (!snapshot) return new Response(null, { status: 400, headers });
  const id = await shares.create(snapshot);
  return Response.json({ id }, { status: 201, headers });
};
