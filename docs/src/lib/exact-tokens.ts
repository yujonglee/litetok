import type { Share } from './shares';

const encodings: Record<string, () => Promise<{ countTokens: typeof import('gpt-tokenizer').countTokens }>> = {
  cl100k_base: () => import('gpt-tokenizer/encoding/cl100k_base'),
  o200k_base: () => import('gpt-tokenizer/encoding/o200k_base'),
};

/** Exact count for OpenAI tokenizers. Open models can share an estimator without sharing a vocabulary. */
export async function countExactTokens({
  text,
  model,
  tokenizer,
}: Pick<Share, 'text' | 'model' | 'tokenizer'>): Promise<number | undefined> {
  if (model?.includes('/') && !model.startsWith('openai/')) return undefined;
  if (!Object.hasOwn(encodings, tokenizer)) return undefined;
  const { countTokens } = await encodings[tokenizer]!();
  // Shared text is user input, so special token markers count as ordinary text.
  return countTokens(text, { disallowedSpecial: new Set() });
}
