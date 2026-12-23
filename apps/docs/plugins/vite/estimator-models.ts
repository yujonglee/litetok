import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import type { Plugin } from 'vite';
import type { Estimator, EstimatorCatalog } from '../../src/lib/model-catalog.ts';

const path = fileURLToPath(new URL('../../../../bindings/node/catalog-snapshot.json', import.meta.url));
const suffix = '?estimators';

type Assignment = 'unsupported' | { raw_text: { fit: string } } | { single_user_request: { fit: string } };
type Training = { raw_text: { counts_sha256?: string } } | { single_user_request: { model: string } };

interface Snapshot {
  tokenizers: { id: string; assignment: Assignment }[];
  fits: { id: string; training: Training }[];
  models: { id: string; tokenizer: string; prefix?: boolean; exact: 'unsupported' | Record<string, unknown> }[];
}

/** Only project picker and counting metadata from the validated WASM snapshot. */
export async function readEstimatorCatalog() {
  const { tokenizers, fits, models }: Snapshot = JSON.parse(await readFile(path, 'utf8'));
  const estimators: Record<string, Estimator> = {};
  const training = new Map(fits.map((fit) => [fit.id, fit.training]));
  for (const { id, assignment } of tokenizers) {
    if (assignment === 'unsupported') continue;
    const fit = 'raw_text' in assignment ? assignment.raw_text.fit : assignment.single_user_request.fit;
    const source = training.get(fit)!;
    // Only hosted raw-text fits lack a reusable counts digest.
    estimators[id] =
      'single_user_request' in source
        ? { id: fit, kind: 'single-user', model: source.single_user_request.model }
        : { id: fit, kind: source.raw_text.counts_sha256 ? 'text' : 'hosted-text' };
  }

  const catalog: EstimatorCatalog = {
    estimators,
    models: {},
    prefixes: {},
    withoutEncoder: [],
    withoutEncoderPrefixes: [],
    withoutExactSource: [],
  };
  const prefixes = models.filter((rule) => rule.prefix && Object.hasOwn(estimators, rule.tokenizer));
  for (const { id, tokenizer, prefix, exact } of models) {
    // Keep inactive rules that mask a broader active prefix, as in the runtime's strict tables.
    const active = Object.hasOwn(estimators, tokenizer);
    if (!active && !prefixes.some((rule) => rule.id !== id && id.startsWith(rule.id))) continue;
    const mappings = prefix ? catalog.prefixes : catalog.models;
    mappings[id] = tokenizer;
    if (!active || (exact !== 'unsupported' && 'built_in' in exact)) continue;
    (prefix ? catalog.withoutEncoderPrefixes : catalog.withoutEncoder).push(id);
    if (!prefix && exact === 'unsupported' && estimators[tokenizer]?.kind === 'text') {
      catalog.withoutExactSource.push(id);
    }
  }
  return { catalog, files: [path] };
}

export function estimatorModels(): Plugin {
  return {
    name: 'estimator-models',
    enforce: 'pre',
    async load(id) {
      if (!id.endsWith('model-catalog.ts' + suffix)) return;
      const { catalog, files } = await readEstimatorCatalog();
      for (const file of files) this.addWatchFile(file);
      return 'export default ' + JSON.stringify(catalog);
    },
  };
}
