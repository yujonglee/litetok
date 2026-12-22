import { exactCountResult } from '@stopdividingbyfour/tokenizer-contract';
import { mutationOptions, queryOptions, skipToken } from '@tanstack/react-query';
import { z } from 'zod';

export interface ShareDraft {
  text: string;
  model: string;
}

const createShareResponse = z.object({ id: z.string(), exactTokens: z.int().nonnegative().nullish() });
type SavedShare = z.infer<typeof createShareResponse>;

const TYPING_PAUSE_MS = 250;
const STARTING_POLL_MS = 500;

class ApiError extends Error {
  readonly status: number;
  constructor(status: number, message: string) {
    super(message);
    this.status = status;
  }
}

const messages: Record<number, string> = {
  413: 'Keep shared text under 32 KiB.',
  429: 'Too many requests. Try again in a minute.',
};

async function post(url: URL, body: object, failure: string, signal?: AbortSignal): Promise<Response> {
  const response = await fetch(url, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ ...body, locale: navigator.language }),
    signal,
  });
  if (!response.ok) throw new ApiError(response.status, messages[response.status] ?? failure);
  return response;
}

/** Query cancels the signal when the draft changes, so only the last edit in a burst reaches the network. */
function typingPause(signal: AbortSignal): Promise<void> {
  return new Promise((resolve, reject) => {
    const timer = setTimeout(resolve, TYPING_PAUSE_MS);
    signal.addEventListener('abort', () => {
      clearTimeout(timer);
      reject(signal.reason);
    });
  });
}

const retry = (failures: number, error: Error) => failures < 2 && !(error instanceof ApiError && error.status < 500);

async function dataUrl(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result as string);
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(blob);
  });
}

/** Requests against the docs Worker at `worker`. Results depend only on the draft, so they never go stale. */
export function shareQueries(worker: string) {
  const base = () => new URL(worker, window.location.href);
  return {
    /** Asks again while the server is starting. */
    exactCount: ({ text, model }: ShareDraft, saved?: SavedShare) =>
      queryOptions({
        queryKey: ['exact-count', worker, model, text, saved?.id],
        queryFn: async ({ signal }) => {
          if (saved?.exactTokens != null) return { status: 'counted' as const, tokens: saved.exactTokens };
          await typingPause(signal);
          const response = await post(
            new URL('api/exact-count', base()),
            { text, model, shareId: saved?.id },
            'Exact count unavailable right now.',
            signal,
          );
          return exactCountResult.parse(await response.json());
        },
        refetchInterval: ({ state }) =>
          state.status === 'success' && state.data?.status === 'starting' && STARTING_POLL_MS,
        staleTime: Infinity,
        retry,
      }),
    /** The social card as a data URL. */
    card: ({ text, model }: ShareDraft, exactTokens: number | null) =>
      queryOptions({
        queryKey: ['share-card', worker, model, text, exactTokens],
        queryFn: async ({ signal }) => {
          await typingPause(signal);
          const response = await post(
            new URL('api/shares/og.png', base()),
            { text, model, exactTokens },
            'Could not render preview image.',
            signal,
          );
          return {
            url: await dataUrl(await response.blob()),
            missingGlyphs: response.headers.has('X-Missing-Glyphs'),
          };
        },
        // Keeps the estimate-only card up while the one with the exact count renders.
        placeholderData: (previous, query) =>
          query?.queryKey[2] === model && query.queryKey[3] === text ? previous : undefined,
        staleTime: Infinity,
        retry,
      }),
    /** The public card of a created share, drawn with every font the draft card leaves out. */
    /** Drawn again once the exact count arrives, since an image drawn without it is not cached. */
    savedCard: (shareUrl: string | undefined, exactTokens: number | null) =>
      queryOptions({
        queryKey: ['saved-card', shareUrl, exactTokens],
        queryFn: shareUrl
          ? async ({ signal }) => {
              const response = await fetch(`${shareUrl}/og.png`, { signal });
              if (!response.ok) throw new ApiError(response.status, 'Could not load the final image.');
              return dataUrl(await response.blob());
            }
          : skipToken,
        placeholderData: (previous, query) => (query?.queryKey[1] === shareUrl ? previous : undefined),
        staleTime: Infinity,
        retry,
      }),
    create: () =>
      mutationOptions({
        mutationFn: async ({ text, model }: ShareDraft) => {
          const response = await post(
            new URL('api/shares', base()),
            { text, model },
            'Could not create share link. Try again.',
          );
          const saved = createShareResponse.parse(await response.json());
          return { ...saved, url: new URL('s/' + saved.id, base()).href };
        },
      }),
  };
}
