import { readdir, readFile } from 'node:fs/promises';
import { basename, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parse } from 'smol-toml';

const registry = fileURLToPath(new URL('../../../crates/stopdividingbyfour-registry/media/image/', import.meta.url));
const suffix = '?rules';

/** The registry's image formulas, and the models and prefixes each one applies to. */
export async function readImageRules() {
  /** @type {import('../src/lib/image-grid').ImageRules} */
  const rules = { formulas: {}, models: {}, prefixes: {} };
  const files = (await readdir(registry)).toSorted().map((name) => join(registry, name));
  for (const file of files) {
    const { formula, models = [], prefixes = [] } = parse(await readFile(file, 'utf8'));
    const spec = basename(file, '.toml');
    rules.formulas[spec] = formula;
    for (const model of models) rules.models[model] = spec;
    for (const prefix of prefixes) rules.prefixes[prefix] = spec;
  }
  return { rules, files };
}

export function imageRules() {
  return {
    name: 'image-rules',
    enforce: 'pre',
    async load(id) {
      if (!id.endsWith('image-grid.ts' + suffix)) return;
      const { rules, files } = await readImageRules();
      for (const file of files) this.addWatchFile(file);
      return 'export default ' + JSON.stringify(rules);
    },
  };
}
