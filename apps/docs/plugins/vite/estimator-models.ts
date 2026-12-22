import { glob, readFile } from 'node:fs/promises';
import { basename, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parse } from 'smol-toml';
import type { Plugin } from 'vite';
import type { EstimatorCatalog } from '../../src/lib/model-catalog.ts';

const registry = fileURLToPath(new URL('../../../../crates/stopdividingbyfour-registry/', import.meta.url));
const suffix = '?estimators';

interface FamilyEntry {
  models?: string[];
  prefixes?: string[];
  checkpoints?: Record<string, unknown>;
}

/** `families/<family>/<tokenizer>.toml`. */
interface FamilySpec {
  source?: FamilyEntry[];
  estimator?: { id: string; scope: 'raw_text' | 'single_user_request'; train_on: string };
}

async function readToml<T>(path: string) {
  return parse(await readFile(path, 'utf8')) as T;
}

/** Joins the model catalog with the shipped estimators: model -> tokenizer family -> estimator. */
export async function readEstimatorCatalog() {
  const catalog: EstimatorCatalog = { estimators: {}, models: {}, prefixes: {} };
  const families = join(registry, 'families');
  const lock = join(families, 'sources.lock.toml');
  const files = [lock];
  const { artifact } = await readToml<{ artifact: (FamilyEntry & { tokenizer: string })[] }>(lock);
  for await (const file of glob('*/*.toml', { cwd: families })) {
    const path = join(families, file);
    files.push(path);
    const { source = [], estimator } = await readToml<FamilySpec>(path);
    if (!estimator) continue;
    const tokenizer = basename(file, '.toml');
    catalog.estimators[estimator.id] =
      estimator.scope === 'single_user_request' ? { kind: 'single-user', model: estimator.train_on } : { kind: 'text' };
    const locked = artifact.filter((entry) => entry.tokenizer === tokenizer);
    for (const entry of [...source, ...locked]) {
      for (const model of [...(entry.models ?? []), ...Object.keys(entry.checkpoints ?? {})]) {
        catalog.models[model] = estimator.id;
      }
      for (const prefix of entry.prefixes ?? []) catalog.prefixes[prefix] = estimator.id;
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
