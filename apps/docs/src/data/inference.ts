import { z } from 'astro/zod';
import { parse } from 'smol-toml';
import { TextTokenizer } from 'stopdividingbyfour/wasm';

const models = import.meta.glob<string>(
  '../../../../crates/stopdividingbyfour-registry/tokenizers/o200k_base/generated/model.toml',
  { eager: true, query: '?raw', import: 'default' },
);
const [model] = Object.values(models);
if (!model) throw new Error('Missing o200k_base registry data');

export const input = 'requestId:  123456, destination: 東京';

// Nonzero entries from stopdividingbyfour_core::features(input.as_bytes()), in linear-v1 order.
export const features = {
  bias: 1,
  lower: 19,
  case_changes: 1,
  space_runs: 3,
  punct_runs: 3,
  digit_groups: 2,
  pair_surprise: 1193 / 16,
  han: 2,
};

export const { weights } = z
  .object({ contract: z.literal('linear-v1'), weights: z.record(z.string(), z.number()) })
  .parse(parse(model));
export const contributions = Object.entries(features).map(([name, value]) => {
  const coefficient = weights[name];
  if (coefficient === undefined) throw new Error(`Missing o200k_base weight for ${name}`);
  const weight = Math.fround(coefficient);
  return { name, value, weight, product: Math.fround(value * weight) };
});

// Show the intermediate sum at the SDK's precision and check it against the bundled estimator.
export const score = contributions.reduce((sum, { product }) => Math.fround(sum + product), 0);
export const estimate = new TextTokenizer('o200k_base').countEstimate(input);
if (Math.round(score) !== estimate) throw new Error('Inference example disagrees with the o200k_base estimator');
