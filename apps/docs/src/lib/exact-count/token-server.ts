import type { ExactCountResult, TokenizerService } from '@stopdividingbyfour/tokenizer-contract';
import type { EstimatorCatalog } from '../model-catalog.ts';
import type { CounterBackend } from './counter.ts';

/** Counts with the token counting server (`apps/server`), reached through a service binding. */
export function tokenServerCounter(server: TokenizerService, catalog: EstimatorCatalog): CounterBackend {
  return {
    supports({ model, tokenizer }) {
      const kind = catalog.estimators[tokenizer]?.kind;
      if (kind === 'text') return true;
      return kind === 'hosted-text' && model.startsWith('grok-') && catalog.models[model] === tokenizer;
    },
    async count({ text, model, tokenizer }, { startupWaitMs, timeoutMs }) {
      let timer: ReturnType<typeof setTimeout> | undefined;
      const timeout = new Promise<ExactCountResult>((resolve) => {
        timer = setTimeout(resolve, timeoutMs, { status: 'failed' });
      });
      try {
        const request =
          catalog.estimators[tokenizer]?.kind === 'hosted-text'
            ? { text, model, passthrough: 'grok' as const }
            : { text, model };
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
