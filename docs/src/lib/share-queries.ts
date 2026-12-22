import { keepPreviousData, mutationOptions, queryOptions } from '@tanstack/react-query';
import { z } from 'zod';

export interface ShareDraft {
  text: string;
  model: string;
}

const exactCountResponse = z.object({ tokens: z.int().nonnegative().nullable() });
export type ExactCountResponse = z.infer<typeof exactCountResponse>;

const createShareResponse = z.object({ id: z.string() });

const TYPING_PAUSE_MS = 250;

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
    /** The exact count, or `null` when the model has no public tokenizer. */
    exactCount: ({ text, model }: ShareDraft) =>
      queryOptions({
        queryKey: ['exact-count', worker, model, text],
        queryFn: async ({ signal }) => {
          await typingPause(signal);
          const response = await post(
            new URL('api/exact-count', base()),
            { text, model },
            'Count unavailable.',
            signal,
          );
          return exactCountResponse.parse(await response.json()).tokens;
        },
        staleTime: Infinity,
        retry,
      }),
    /** The social card as a data URL. The previous card stays visible while the next one renders. */
    card: ({ text, model }: ShareDraft, exactTokens: number | null) =>
      queryOptions({
        queryKey: ['share-card', worker, model, text, exactTokens],
        queryFn: async ({ signal }) => {
          const response = await post(
            new URL('api/shares/og.png', base()),
            { text, model, exactTokens },
            'Could not render preview image.',
            signal,
          );
          return dataUrl(await response.blob());
        },
        staleTime: Infinity,
        placeholderData: keepPreviousData,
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
          const { id } = createShareResponse.parse(await response.json());
          return new URL('s/' + id, base()).href;
        },
      }),
  };
}
