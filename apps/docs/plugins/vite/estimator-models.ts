import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { parse } from 'smol-toml';
import type { Plugin } from 'vite';
import type { EstimatorCatalog } from '../../src/lib/model-catalog.ts';

const path = fileURLToPath(new URL('../../../../bindings/node/estimator-catalog.toml', import.meta.url));
const suffix = '?estimators';

/** The runtime generates this alongside the WASM model tables. */
export async function readEstimatorCatalog() {
  const catalog = parse(await readFile(path, 'utf8')) as unknown as EstimatorCatalog;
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
