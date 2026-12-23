import { estimateTokens, tokenizerForModel } from './model-estimates';
import { naiveTokens } from './naive';
import type { Share } from './shares';

export function estimateShare(share: Pick<Share, 'text' | 'model' | 'tokenizer'>) {
  const chars = Array.from(share.text).length;
  const tokenizer = tokenizerForModel(share.model) ?? share.tokenizer;
  const tokens = estimateTokens(share.model, tokenizer, share.text);
  return { chars, tokens, naive: naiveTokens(chars) };
}
