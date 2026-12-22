import type { ExactCountResult, TokenizerService } from '@stopdividingbyfour/tokenizer-contract';
import type { CounterBackend, CountInput } from './counter.ts';

/** Counts with the token counting server (`apps/server`), reached through a service binding. */
export function tokenServerCounter(server: TokenizerService, supports: (input: CountInput) => boolean): CounterBackend {
  return {
    supports,
    async count({ text, model, tokenizer }, { startupWaitMs, timeoutMs }) {
      const request = { text, ...(model === null ? { tokenizer } : { model }) };
      let timer: ReturnType<typeof setTimeout> | undefined;
      const timeout = new Promise<ExactCountResult>((resolve) => {
        timer = setTimeout(resolve, timeoutMs, { status: 'failed' });
      });
      try {
        return await Promise.race([server.countExact(request, { startupWaitMs }), timeout]);
      } catch (error) {
        console.error(error);
        return { status: 'failed' };
      } finally {
        clearTimeout(timer);
      }
    },
  };
}
