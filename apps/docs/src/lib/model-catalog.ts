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
  withoutExactSource: string[];
}

export interface ModelGroup {
  label: string;
  models: string[];
}

/** Only an explicitly registered hosted model can forward text to a provider. */
export function hostedProvider(catalog: EstimatorCatalog, model: string): 'grok' | undefined {
  if (!model.startsWith('grok-') || !Object.hasOwn(catalog.models, model)) return;
  const tokenizer = catalog.models[model]!;
  if (catalog.estimators[tokenizer]?.kind === 'hosted-text') return 'grok';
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

const providers: [string, RegExp][] = [
  [
    'OpenAI',
    /^(gpt-|o\d|text-(embedding|ada|babbage|curie|davinci|search|similarity)-|code-(cushman|davinci|search)-|babbage-|davinci-|(ada|babbage|curie|davinci|gpt2|cushman-codex)$)/,
  ],
  ['Anthropic', /^claude-/],
  ['Google', /^gemini-/],
  ['xAI', /^grok-/],
  ['Mistral', /^(open-)?(mistral|mixtral|ministral|magistral|codestral|devstral|pixtral|voxtral)-/],
  ['Cohere', /^(c4ai-aya|cohere-transcribe|command|embed|north|parse|rerank|tiny-aya)-/],
];

export function groupModels(catalog: EstimatorCatalog): ModelGroup[] {
  const labels = [...providers.map(([label]) => label), 'Open models', 'Other'];
  const groups = new Map<string, ModelGroup>(labels.map((label) => [label, { label, models: [] }]));
  for (const model of Object.keys(catalog.models)) {
    if (!resolveModel(catalog, model)) continue;
    const label = model.includes('/')
      ? 'Open models'
      : (providers.find(([, pattern]) => pattern.test(model))?.[0] ?? 'Other');
    groups.get(label)!.models.push(model);
  }
  const populated = [...groups.values()].filter((group) => group.models.length > 0);
  for (const group of populated) group.models.sort((a, b) => a.localeCompare(b, 'en', { numeric: true }));
  return populated;
}
