import { z } from 'astro/zod';
import { parse } from 'smol-toml';
import { tokenizerReports } from './reports';

const files = import.meta.glob<string>('../../../../crates/stopdividingbyfour-registry/families/sources.lock.toml', {
  eager: true,
  query: '?raw',
  import: 'default',
});

/** The tokenizer whose labels trained each tokenizer's weights. */
const { fits } = z.object({ fits: z.record(z.string(), z.string()) }).parse(parse(Object.values(files)[0]!));
const published = new Set(tokenizerReports.map(({ tokenizer }) => tokenizer));

export const tokenizers = Object.keys(fits).length;
export const own = Object.entries(fits).filter(([id, donor]) => id === donor).length;

/** Tokenizers that share weights, by donor. Those with equal counts publish no weights of their own. */
export const shared = Object.entries(
  Object.groupBy(
    Object.entries(fits).filter(([id, donor]) => id !== donor),
    ([, donor]) => donor,
  ),
).map(([donor, users = []]) => ({
  donor,
  equal: users.map(([id]) => id).filter((id) => !published.has(id)),
  close: users.map(([id]) => id).filter((id) => published.has(id)),
}));
