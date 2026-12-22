import type { CounterBackend } from './counter.ts';

const encodings: Record<string, () => Promise<{ countTokens: typeof import('gpt-tokenizer').countTokens }>> = {
  cl100k_base: () => import('gpt-tokenizer/encoding/cl100k_base'),
  o200k_base: () => import('gpt-tokenizer/encoding/o200k_base'),
};

/** Counts OpenAI models in process. Open models can share an estimator without sharing a vocabulary. */
export const openAiCounter: CounterBackend = {
  supports({ model, tokenizer }) {
    if (model?.includes('/') && !model.startsWith('openai/')) return false;
    return Object.hasOwn(encodings, tokenizer);
  },
  async count({ text, tokenizer }) {
    const { countTokens } = await encodings[tokenizer]!();
    // Shared text is user input, so special token markers count as ordinary text.
    return { status: 'counted', tokens: countTokens(text, { disallowedSpecial: new Set() }) };
  },
};
