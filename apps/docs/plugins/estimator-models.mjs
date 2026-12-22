import { readdir, readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parse } from 'smol-toml';

const registry = fileURLToPath(new URL('../../../crates/stopdividingbyfour-registry/', import.meta.url));
const suffix = '?estimators';

async function readToml(path) {
  return parse(await readFile(path, 'utf8'));
}

/** Joins the model catalog with the shipped estimators: model -> tokenizer family -> estimator. */
export async function readEstimatorCatalog() {
  /** @type {import('../src/lib/model-catalog').EstimatorCatalog} */
  const catalog = { estimators: {}, models: {}, prefixes: {} };
  const files = [];
  for (const tokenizer of (await readdir(join(registry, 'tokenizers'))).toSorted()) {
    const { family, source } = await readToml(join(registry, 'tokenizers', tokenizer, 'tokenizer.toml'));
    const familyFile = join(registry, 'families', family, `${tokenizer}.toml`);
    files.push(familyFile, join(registry, 'tokenizers', tokenizer, 'tokenizer.toml'));

    catalog.estimators[tokenizer] =
      source.type === 'single_user_counts' ? { kind: 'single-user', model: source.model } : { kind: 'text' };
    const { variant = [], mapping = [] } = await readToml(familyFile);
    for (const entry of [...variant, ...mapping]) {
      for (const model of [...(entry.models ?? []), ...Object.keys(entry.checkpoints ?? {})]) {
        catalog.models[model] = tokenizer;
      }
      for (const prefix of entry.prefixes ?? []) catalog.prefixes[prefix] = tokenizer;
    }
  }
  return { catalog, files };
}

export function estimatorModels() {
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
