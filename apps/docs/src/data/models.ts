import { z } from 'astro/zod';
import { parse } from 'smol-toml';
import { RequestReport, TokenizerReport } from './reports';

const reports = import.meta.glob('../../../../crates/stopdividingbyfour-registry/tokenizers/*/generated/report.json', {
  eager: true,
  import: 'default',
});
const models = import.meta.glob<string>(
  '../../../../crates/stopdividingbyfour-registry/tokenizers/*/generated/model.toml',
  {
    eager: true,
    query: '?raw',
    import: 'default',
  },
);

export interface ModelSize {
  name: string;
  bytes: number;
}

function weightBytes(name: string, reportPath: string): number {
  const toml = models[reportPath.replace(/report\.json$/, 'model.toml')];
  if (toml === undefined) throw new Error(`Missing model.toml for ${name}`);
  const { weights } = parse(toml);
  if (typeof weights !== 'object' || Array.isArray(weights)) throw new Error(`Missing model weights for ${name}`);
  return Object.keys(weights).length * Float32Array.BYTES_PER_ELEMENT;
}

const named = Object.entries(reports).map(([path, json]) => {
  const report = z.union([TokenizerReport, RequestReport]).parse(json);
  const [kind, name] =
    'tokenizer' in report ? (['tokenizer', report.tokenizer] as const) : (['request', report.model] as const);
  return { kind, name, bytes: weightBytes(name, path) };
});

const byName = (a: ModelSize, b: ModelSize) => a.name.localeCompare(b.name);

export const modelSizes: readonly ModelSize[] = [
  ...named.filter((model) => model.kind === 'tokenizer').toSorted(byName),
  ...named.filter((model) => model.kind === 'request'),
].map(({ name, bytes }) => ({ name, bytes }));

export const totalModelBytes = modelSizes.reduce((sum, model) => sum + model.bytes, 0);
