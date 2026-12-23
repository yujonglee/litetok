import { estimateWith } from './estimate-with';
import { groupModels, hostedProvider as providerFor, resolveModel } from './model-catalog';
import catalog from './model-catalog.ts?estimators';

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

export function includesMessageFraming(tokenizer: string): boolean {
  return catalog.estimators[tokenizer]?.kind === 'single-user';
}

/** The provider model each single-user estimator was trained on. */
export const MEASURED_MODELS = Object.values(catalog.estimators).flatMap((estimator) =>
  estimator.kind === 'single-user' ? [estimator.model] : [],
);

export function estimateTokens(model: string, tokenizer: string, text: string): number {
  return estimateWith(catalog, model, tokenizer, text);
}
