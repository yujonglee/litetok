export const DEFAULT_MODEL = 'gpt-5';

export type Estimator =
  | { id: string; kind: 'text' | 'hosted-text' }
  | { id: string; kind: 'single-user'; model: string };

/** Names what applies to each model ID, or to every ID with a prefix. */
export interface ModelMap {
  models: Record<string, string>;
  prefixes: Record<string, string>;
}

export interface EstimatorCatalog extends ModelMap {
  estimators: Record<string, Estimator>;
  withoutEncoder: string[];
  withoutEncoderPrefixes: string[];
}

export interface ModelGroup {
  label: string;
  models: string[];
}

/** Mirrors the runtime resolver: exact model ID first, then the longest matching prefix. */
export function resolveModel(catalog: ModelMap, model: string): string | undefined {
  const match = lookup(catalog, model);
  if (!match) return;
  const id = match.tokenizer;
  if ('estimators' in catalog && !Object.hasOwn((catalog as EstimatorCatalog).estimators, id)) return;
  return id;
}

export function allowsEncoder(catalog: EstimatorCatalog, model: string, tokenizer: string): boolean {
  const match = lookup(catalog, model);
  if (!match || match.tokenizer !== tokenizer) return false;
  return match.prefix
    ? !catalog.withoutEncoderPrefixes.includes(match.prefix)
    : !catalog.withoutEncoder.includes(model);
}

function lookup(catalog: ModelMap, model: string) {
  // ModelId accepts any nonempty ID without Unicode whitespace or control characters.
  if (!model || /[\p{White_Space}\p{Cc}]/u.test(model)) return;
  if (Object.hasOwn(catalog.models, model)) return { tokenizer: catalog.models[model]! };
  const prefix = Object.keys(catalog.prefixes)
    .filter((candidate) => model.startsWith(candidate) && (!model.includes('/') || candidate.includes('/')))
    .toSorted((a, b) => b.length - a.length)[0];
  if (prefix) return { tokenizer: catalog.prefixes[prefix]!, prefix };
}

export function groupModels(catalog: EstimatorCatalog): ModelGroup[] {
  const openAI: ModelGroup = { label: 'OpenAI', models: [] };
  const anthropic: ModelGroup = { label: 'Anthropic', models: [] };
  const google: ModelGroup = { label: 'Google', models: [] };
  const xai: ModelGroup = { label: 'xAI', models: [] };
  const open: ModelGroup = { label: 'Open models', models: [] };
  for (const model of Object.keys(catalog.models)) {
    if (!resolveModel(catalog, model)) continue;
    if (model.includes('/')) open.models.push(model);
    else if (model.startsWith('claude-')) anthropic.models.push(model);
    else if (model.startsWith('gemini-')) google.models.push(model);
    else if (model.startsWith('grok-')) xai.models.push(model);
    else openAI.models.push(model);
  }
  const groups = [openAI, anthropic, google, xai, open];
  for (const group of groups) group.models.sort((a, b) => a.localeCompare(b, 'en', { numeric: true }));
  return groups.filter((group) => group.models.length > 0);
}
