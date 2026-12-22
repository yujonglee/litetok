import { estimateSingleUser, TextTokenizer } from 'stopdividingbyfour/wasm';
import { groupModels, resolveModel } from './model-catalog';
import catalog from './model-catalog.ts?estimators';

export const MODEL_GROUPS = groupModels(catalog);

export function tokenizerForModel(model: string): string | undefined {
  return resolveModel(catalog, model);
}

export function includesMessageFraming(tokenizer: string): boolean {
  return catalog.estimators[tokenizer]?.kind === 'single-user';
}

/** The provider model each single-user estimator was trained on. */
export const MEASURED_MODELS = Object.values(catalog.estimators).flatMap((estimator) =>
  estimator.kind === 'single-user' ? [estimator.model] : [],
);

export function estimateTokens(tokenizer: string, text: string): number {
  const estimator = catalog.estimators[tokenizer];
  if (estimator?.kind === 'single-user') return text.length > 0 ? estimateSingleUser(estimator.model, text) : 0;
  return new TextTokenizer(tokenizer).countEstimate(text);
}
