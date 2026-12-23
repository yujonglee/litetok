import type { CorpusSample } from './corpus-samples.ts';
import type { SavedDraft } from './draft-url.ts';
import { estimateWith } from './estimate-with.ts';
import { groupModels, hostedProvider as providerFor, resolveModel } from './model-catalog.ts';
import catalog from './model-catalog.ts?estimators';
import { computeNaiveErrorPercent, naiveTokens } from './naive.ts';

export const MODEL_GROUPS = groupModels(catalog);

export function hostedProvider(model: string) {
  return providerFor(catalog, model);
}

export function isHostedTokenizer(tokenizer: string): boolean {
  return catalog.estimators[tokenizer]?.kind === 'hosted-text';
}

export function tokenizerForModel(model: string): string | undefined {
  return resolveModel(catalog, model);
}

export function estimateTokens(model: string, tokenizer: string, text: string): number {
  return estimateWith(catalog, model, tokenizer, text);
}

const ENCODER = new TextEncoder();

export function computeLiveEstimate({ text, model, exactTokens }: SavedDraft, sample?: CorpusSample) {
  const bytes = ENCODER.encode(text).byteLength;
  const chars = Array.from(text).length;
  const naive = naiveTokens(chars);
  const nonEmpty = text.length > 0;

  const tokenizer = tokenizerForModel(model);
  const tokens = nonEmpty && tokenizer ? estimateTokens(model, tokenizer, text) : 0;
  const framed = tokenizer !== undefined && catalog.estimators[tokenizer]?.kind === 'single-user';
  // A model can reuse a tokenizer's estimator without sharing its exact counts.
  const canUseSample = sample && tokenizer !== undefined && !catalog.withoutExactSource.includes(model);
  const exact = exactTokens ?? (canUseSample ? sample.exact[tokenizer] : undefined);
  const deltaPercent = nonEmpty ? computeNaiveErrorPercent(tokens, naive, exact) : 0;

  return { bytes, chars, naive, tokens, framed, exact, deltaPercent, nonEmpty };
}
