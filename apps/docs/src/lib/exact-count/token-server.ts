import { z } from 'zod';
import type { CounterBackend, CountInput } from './counter.ts';

const countResponse = z.object({ mode: z.literal('exact'), count: z.int().nonnegative() });

// The server answers these when it does not know the model or has no exact tokenizer for it.
const NO_EXACT_COUNT = new Set([404, 422]);

/** Counts with the token counting server (`apps/server`), reached through a service binding. */
export function tokenServerCounter(
  server: { fetch(url: string, init: RequestInit): Promise<Response> },
  supports: (input: CountInput) => boolean,
): CounterBackend {
  return {
    supports,
    async count({ text, model, tokenizer }, signal) {
      // The binding ignores the host, but the server Worker's dev server only accepts localhost.
      const response = await server.fetch('http://localhost/count', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ ...(model === null ? { tokenizer } : { model }), mode: 'exact', text }),
        signal,
      });
      if (NO_EXACT_COUNT.has(response.status)) return null;
      if (!response.ok) throw new Error(`Token counting server returned ${response.status}`);
      return countResponse.parse(await response.json()).count;
    },
  };
}
