import type { CountResult, TokenizerService } from '@stopdividingbyfour/tokenizer-contract';
import { hostedProvider, type EstimatorCatalog } from '../model-catalog.ts';
import type { CounterBackend } from './counter.ts';

/** Counts with the token counting server (`apps/server`), reached through a service binding. */
export function tokenServerCounter(server: TokenizerService, catalog: EstimatorCatalog): CounterBackend {
  return {
    supports({ model, tokenizer }) {
      if (hostedProvider(catalog, model)) return catalog.models[model] === tokenizer;
      return catalog.estimators[tokenizer]?.kind === 'text';
    },
    async count({ text, model }, { startupWaitMs, timeoutMs }) {
      let timer: ReturnType<typeof setTimeout> | undefined;
      const timeout = new Promise<CountResult>((resolve) => {
        timer = setTimeout(resolve, timeoutMs, { status: 'failed' });
      });
      try {
        const passthrough = hostedProvider(catalog, model);
        const request = passthrough ? { text, model, passthrough } : { text, model };
        return await Promise.race([server.count(request, { startupWaitMs }), timeout]);
      } catch (error) {
        console.error(error);
        return { status: 'failed' };
      } finally {
        clearTimeout(timer);
      }
    },
  };
}
