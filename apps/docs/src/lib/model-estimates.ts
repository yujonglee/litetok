import { estimateWith } from './estimate-with';
import { groupModels, resolveModel } from './model-catalog';
import catalog from './model-catalog.ts?estimators';

export const MODEL_GROUPS = groupModels(catalog);

export function tokenizerForModel(model: string): string | undefined {
  return resolveModel(catalog, model);
}

export function includesMessageFraming(tokenizer: string): boolean {
  return catalog.estimators[tokenizer]?.kind === 'single-user';
}

export function estimateTokens(model: string, tokenizer: string, text: string): number {
  return estimateWith(catalog, model, tokenizer, text);
}
