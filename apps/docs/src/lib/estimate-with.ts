import { estimateMessages, TextTokenizer } from 'stopdividingbyfour/wasm';
import type { EstimatorCatalog } from './model-catalog.ts';

export function messageTokens(model: string, content: string): number {
  return estimateMessages({ model, messages: [{ role: 'user', content }] }).total;
}

export function estimateWith(catalog: EstimatorCatalog, model: string, tokenizer: string, text: string): number {
  if (catalog.estimators[tokenizer]?.kind === 'single-user') return text.length > 0 ? messageTokens(model, text) : 0;
  return new TextTokenizer(tokenizer).countEstimate(text);
}
