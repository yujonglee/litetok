import type { Series } from '@stopdividingbyfour/notebook-core';
import snapshot from '../../data/microbench.json';
import { groupBenchmarks } from '../microbench.mjs';
import { Provenance } from './provenance';

const provenance = Provenance.safeParse('provenance' in snapshot ? snapshot.provenance : undefined).data;
export const microbench = { ...snapshot, provenance };
const legacySnapshot = !('provenance' in snapshot);
export const sections = groupBenchmarks(snapshot.benchmarks, { legacySnapshot });

const byId = new Map(snapshot.benchmarks.map((row) => [row.fullId, row]));

function must(id: string) {
  const row = byId.get(id);
  if (!row) throw new Error(`Missing microbenchmark: ${id}`);
  return row;
}

export const shapes16k = {
  ascii: must('shapes/ascii/16384'),
  latin1: must('shapes/latin1/16384'),
  cjk: must('shapes/cjk/16384'),
};

const shapes = [
  ['ascii', 'ASCII (SIMD fast path)'],
  ['latin1', 'Latin-1'],
  ['cjk', 'CJK & emoji'],
] as const;

export const shapeThroughput: readonly Series[] = shapes.map(([shape, name]) => ({
  name,
  values: ['1024', '16384'].map((size) => must(`shapes/${shape}/${size}`).mbPerSecond!),
}));

export const highlights = [
  { label: 'ASCII estimate (16 KiB)', row: shapes16k.ascii },
  { label: 'Latin-1 estimate (16 KiB)', row: shapes16k.latin1 },
  { label: 'CJK & emoji estimate (16 KiB)', row: shapes16k.cjk },
  { label: 'Request estimate · claude-sonnet-5-5 (1 KiB)', row: must('request/claude-sonnet-5-5/1024') },
  { label: 'Chat framing · 16 messages (o200k_base)', row: must('messages/o200k_base/16') },
  ...(legacySnapshot
    ? [
        { label: 'Exact count · cl100k_base (16 KiB)', row: must('exact/cl100k_base/16384') },
        { label: 'Exact count · o200k_base (16 KiB)', row: must('exact/o200k_base/16384') },
      ]
    : []),
];
