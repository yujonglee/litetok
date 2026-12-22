import { readdir, readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parse } from 'smol-toml';
import type { Plugin } from 'vite';
import type { EstimatorCatalog } from '../../src/lib/model-catalog.ts';

const registry = fileURLToPath(new URL('../../../../crates/stopdividingbyfour-registry/', import.meta.url));
const suffix = '?estimators';

/** `tokenizers/<tokenizer>/tokenizer.toml`. */
interface TokenizerSpec {
  family: string;
  source: { type: 'single_user_counts'; model: string } | { type: 'huggingface' | 'tiktoken' };
}

interface FamilyEntry {
  models?: string[];
  prefixes?: string[];
  checkpoints?: Record<string, unknown>;
}

/** `families/<family>/<tokenizer>.toml`. */
interface FamilySpec {
  variant?: FamilyEntry[];
  mapping?: FamilyEntry[];
}

async function readToml<T>(path: string) {
  return parse(await readFile(path, 'utf8')) as T;
}

/** Joins the model catalog with the shipped estimators: model -> tokenizer family -> estimator. */
export async function readEstimatorCatalog() {
  const catalog: EstimatorCatalog = { estimators: {}, models: {}, prefixes: {} };
  const files: string[] = [];
  for (const tokenizer of (await readdir(join(registry, 'tokenizers'))).toSorted()) {
    const { family, source } = await readToml<TokenizerSpec>(join(registry, 'tokenizers', tokenizer, 'tokenizer.toml'));
    const familyFile = join(registry, 'families', family, `${tokenizer}.toml`);
    files.push(familyFile, join(registry, 'tokenizers', tokenizer, 'tokenizer.toml'));

    catalog.estimators[tokenizer] =
      source.type === 'single_user_counts' ? { kind: 'single-user', model: source.model } : { kind: 'text' };
    const { variant = [], mapping = [] } = await readToml<FamilySpec>(familyFile);
    for (const entry of [...variant, ...mapping]) {
      for (const model of [...(entry.models ?? []), ...Object.keys(entry.checkpoints ?? {})]) {
        catalog.models[model] = tokenizer;
      }
      for (const prefix of entry.prefixes ?? []) catalog.prefixes[prefix] = tokenizer;
    }
  }
  return { catalog, files };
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
