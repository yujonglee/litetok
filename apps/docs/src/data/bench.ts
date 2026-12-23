import type { Series } from '@stopdividingbyfour/notebook-core';
import { z } from 'astro/zod';
import raw from '../../data/bench.json';
import { Provenance, Versions } from './provenance';

const count = z.number().int().nonnegative();
const positive = z.number().positive();

export const Engine = z.enum(['stopdividingbyfour', 'hf', 'tokie', 'gigatoken']);
export type Engine = z.infer<typeof Engine>;
export const Counter = z.enum([...Engine.options, 'noop']);
export type Counter = z.infer<typeof Counter>;

const Host = z.object({ cpu: z.string(), arch: z.string(), os: z.string(), kernel: z.string() });
const Throughput = z.object({
  round: count,
  cpuMsPerMB: positive,
  mbPerSecond: positive,
  tokenSum: count,
});

export const Bench = z.object({
  schemaVersion: z.literal(1),
  provenance: Provenance.optional().catch(undefined),
  versions: Versions.optional().catch(undefined),
  toolchains: z.object({ stable: z.string(), nightly: z.string() }).optional(),
  source: z
    .object({ type: z.string(), repo: z.string(), revision: z.string(), file: z.string(), sha256: z.string() })
    .optional(),
  estimator: z.string(),
  measuredAt: z.iso.datetime(),
  host: Host,
  tokenizer: z.string(),
  protocol: z.object({
    rounds: count,
    requests: count,
    sizes: z.array(count).nonempty(),
    cacheBytes: count,
    loadBytes: count,
    workUs: positive,
    rates: z.array(positive).nonempty(),
    engines: z.array(Engine).nonempty(),
  }),
  cpu: z.array(
    Throughput.extend({
      engine: Engine,
      bytes: count,
      case: z.enum(['varied', 'replay', 'repeat', 'shared-prefix']),
      inputBytes: count,
    }),
  ),
  heldOut: z.object({
    corpusSha256: z.string().optional(),
    minCodePoints: count,
    requests: count,
    inputBytes: count,
    samples: z.array(Throughput.extend({ engine: Engine, case: z.enum(['varied', 'replay']) })),
  }),
  load: z.array(
    z.object({
      engine: Counter,
      rps: positive,
      round: count,
      cpuPercent: z.number().nonnegative(),
      achievedRps: z.number().nonnegative(),
      p99Ms: positive,
    }),
  ),
  growing: z
    .object({
      cpu: z.string(),
      tokenizer: z.string(),
      turns: z.array(count).nonempty(),
      initialBytes: count,
      turnBytes: count,
      samples: z.array(
        z.object({
          engine: Engine,
          mode: z.enum(['full', 'verified', 'append']),
          turns: count,
          medianMs: positive,
        }),
      ),
    })
    .optional(),
  requestLocal: z.object({
    cpu: z.string(),
    tokenizer: z.string(),
    samples: z.array(
      z.object({
        engine: Engine,
        max_bytes: count,
        median_count_us: positive,
        median_lifecycle_us: positive,
        requests: count,
      }),
    ),
  }),
});
export type Bench = z.infer<typeof Bench>;

export const bench: Bench = Bench.parse(raw);

export const engineLabels: Readonly<Record<Counter, string>> = {
  stopdividingbyfour: 'stopdividingbyfour',
  hf: 'Hugging Face',
  tokie: 'Tokie',
  gigatoken: 'Gigatoken',
  noop: 'No counter',
};

function median(values: readonly number[]): number {
  if (values.length !== bench.protocol.rounds || values.length === 0)
    throw new Error(`Expected ${bench.protocol.rounds} rounds, got ${values.length}`);
  const sorted = values.toSorted((a, b) => a - b);
  const mid = Math.floor(sorted.length / 2);
  const upper = sorted[mid];
  if (upper === undefined) throw new Error('Expected non-empty sorted values');
  if (sorted.length % 2) return upper;
  const lower = sorted[mid - 1];
  if (lower === undefined) throw new Error('Expected even-length sorted values');
  return (lower + upper) / 2;
}

export interface PassageRow {
  engine: Engine;
  label: string;
  firstPassMsPerMB: number;
  replayMsPerMB: number;
}

export const passages: readonly PassageRow[] = bench.protocol.engines.map((engine) => {
  const samples = bench.heldOut.samples.filter((sample) => sample.engine === engine);
  const msPerMB = (scenario: 'varied' | 'replay') =>
    median(samples.filter((sample) => sample.case === scenario).map((sample) => sample.cpuMsPerMB));
  return { engine, label: engineLabels[engine], firstPassMsPerMB: msPerMB('varied'), replayMsPerMB: msPerMB('replay') };
});

const { engines, sizes, cacheBytes, rates } = bench.protocol;
type Scenario = Bench['cpu'][number]['case'];

function cpuSamples(engine: Engine, bytes: number, scenario: Scenario) {
  return bench.cpu.filter((row) => row.engine === engine && row.bytes === bytes && row.case === scenario);
}

function cpu(engine: Engine, bytes: number): number {
  return median(cpuSamples(engine, bytes, 'varied').map((row) => row.cpuMsPerMB));
}

function cheapest<T>(rows: readonly T[], cost: (row: T) => number): T {
  const best = rows.toSorted((a, b) => cost(a) - cost(b))[0];
  if (best === undefined) throw new Error('Expected at least one benchmark row');
  return best;
}

const exactEngines = engines.filter((engine) => engine !== 'stopdividingbyfour');

export const cheapestExactPassage: PassageRow = cheapest(
  passages.filter((row) => row.engine !== 'stopdividingbyfour'),
  (row) => row.firstPassMsPerMB,
);

export const firstPassCpu: readonly Series[] = engines.map((engine) => ({
  name: engineLabels[engine],
  values: sizes.map((bytes) => cpu(engine, bytes)),
}));

export const firstPassAtCacheSize = {
  stopdividingbyfour: cpu('stopdividingbyfour', cacheBytes),
  exact: cheapest(
    exactEngines.map((engine) => ({
      label: engineLabels[engine],
      msPerMB: cpu(engine, cacheBytes),
    })),
    (row) => row.msPerMB,
  ),
};

// Older saved notebook cells can still import these series from the original snapshot.
const reuseCases: Scenario[] = ['varied', 'replay', 'repeat', 'shared-prefix'];
const hasReuse = bench.cpu.some((row) => row.case === 'replay');

export const reuseThroughput: readonly Series[] = hasReuse
  ? engines.map((engine) => ({
      name: engineLabels[engine],
      values: reuseCases.map((scenario) =>
        median(cpuSamples(engine, cacheBytes, scenario).map((row) => row.mbPerSecond)),
      ),
    }))
  : [];

const giga = reuseThroughput.find((series) => series.name === engineLabels.gigatoken);
export const gigatokenReuse = giga && { firstPass: giga.values[0], replay: giga.values[1] };

const growingModes = [
  ['stopdividingbyfour', 'verified', 'stopdividingbyfour · verify prefix'],
  ['stopdividingbyfour', 'append', 'stopdividingbyfour · known suffix'],
  ['stopdividingbyfour', 'full', 'stopdividingbyfour · rescan'],
  ['gigatoken', 'full', 'Gigatoken · rescan'],
] as const;

const growing = bench.growing;
export const growingTime: readonly Series[] = growing
  ? growingModes.map(([engine, mode, name]) => ({
      name,
      values: growing.turns.map((turns) => {
        const sample = growing.samples.find((row) => row.engine === engine && row.mode === mode && row.turns === turns);
        if (!sample) throw new Error(`Missing growing sample for ${engine} ${mode} at ${turns} turns`);
        return sample.medianMs;
      }),
    }))
  : [];

export interface LoadRow {
  rps: number;
  counter: Counter;
  label: string;
  completedRps: number;
  cpuPercent: number;
  p99Ms: number;
}

const loadCounters = [...new Set(bench.load.map((row) => row.engine))];

export const loadRows: readonly LoadRow[] = rates.flatMap((rps) =>
  loadCounters.map((counter) => {
    const rows = bench.load.filter((row) => row.rps === rps && row.engine === counter);
    return {
      rps,
      counter,
      label: engineLabels[counter],
      completedRps: median(rows.map((row) => row.achievedRps)),
      cpuPercent: median(rows.map((row) => row.cpuPercent)),
      p99Ms: median(rows.map((row) => row.p99Ms)),
    };
  }),
);

const peakRps = Math.max(...rates);

function atPeak(counter: Counter): LoadRow {
  const row = loadRows.find((candidate) => candidate.rps === peakRps && candidate.counter === counter);
  if (!row) throw new Error(`Missing load rows for ${counter} at ${peakRps} requests per second`);
  return row;
}

export const peakLoad = { rps: peakRps, control: atPeak('noop'), stopdividingbyfour: atPeak('stopdividingbyfour') };
