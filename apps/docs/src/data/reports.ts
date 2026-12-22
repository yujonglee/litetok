import { z } from 'astro/zod';

const Metrics = z.object({
  n: z.number().int().positive(),
  mae: z.number().nonnegative(),
  mape: z.number().nonnegative(),
  p90_ape: z.number().nonnegative(),
  bias_tokens: z.number(),
  over_rate: z.number().min(0).max(1),
});
export type Metrics = z.infer<typeof Metrics>;

const Bands = z.object({ short: Metrics, medium: Metrics, long: Metrics, all: Metrics });

const TokenizerBands = Bands.extend({
  json: Metrics,
  'wiki-en': Metrics,
  'wiki-ja': Metrics,
  'wiki-ru': Metrics,
});

export const TokenizerReport = z.object({
  tokenizer: z.string(),
  family: z.enum(['bpe', 'wordpiece', 'unigram', 'wordlevel', 'unknown']),
  test: TokenizerBands,
  test_chars_per_4: TokenizerBands,
});
export type TokenizerReport = z.infer<typeof TokenizerReport>;

export const RequestReport = z.object({
  model: z.string(),
  count: z.string(),
  test: Bands,
});
export type RequestReport = z.infer<typeof RequestReport>;

const files = import.meta.glob('../../../../crates/stopdividingbyfour-registry/tokenizers/*/generated/report.json', {
  eager: true,
  import: 'default',
});

const reports = Object.values(files).map((json) => z.union([TokenizerReport, RequestReport]).parse(json));

export const tokenizerReports: readonly TokenizerReport[] = reports
  .flatMap((report) => ('tokenizer' in report ? [report] : []))
  .toSorted((a, b) => a.tokenizer.localeCompare(b.tokenizer));

export const requestReports: readonly RequestReport[] = reports.flatMap((report) =>
  'model' in report ? [report] : [],
);
