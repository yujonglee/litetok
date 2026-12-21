// The published groups describe one timed iteration. Use exact Criterion IDs so
// a missing case or renamed group fails both capture and the static site build.
const sizes = [1024, 16384];
const limits = [256, ...sizes];
const turns = [1, 8, 32, 64];
const count = 'stopdividingbyfour/cl100k_base';
const groups = [
  {
    suite: 'api',
    title: 'Text shapes · one estimate',
    group: 'shapes',
    throughput: true,
    cases: ['ascii', 'latin1', 'cjk'].flatMap((shape) => sizes.map((size) => `${shape}/${size}`)),
  },
  {
    suite: 'api',
    title: 'Exact counting · one prompt',
    group: 'exact',
    throughput: true,
    cases: ['cl100k_base', 'o200k_base'].flatMap((name) => sizes.map((size) => `${name}/${size}`)),
  },
  {
    suite: 'api',
    title: 'Request estimate · one user message',
    group: 'request',
    throughput: true,
    cases: ['claude-sonnet-5-5/1024'],
  },
  { suite: 'api', title: 'Chat estimate · 16 messages', group: 'messages/o200k_base/16', cases: [''] },
  { suite: 'count', title: 'Repeat · one warm prompt', group: `${count}/repeat`, throughput: true, cases: limits },
  { suite: 'count', title: 'Replay · 32 warm prompts', group: `${count}/replay`, throughput: true, cases: limits },
  { suite: 'count', title: 'Full history · one conversation', group: `${count}/growing/full`, cases: turns },
  {
    suite: 'count',
    title: 'Verified prefix prototype · one conversation',
    group: `${count}/growing/verified`,
    cases: turns,
  },
  { suite: 'count', title: 'Append suffix · one conversation', group: `${count}/growing/append`, cases: turns },
];

export function groupBenchmarks(benchmarks) {
  const remaining = new Map(benchmarks.map((row) => [row.fullId, row]));
  if (remaining.size !== benchmarks.length) throw new Error('Duplicate Criterion ID');
  const sections = groups.map(({ suite, title, group, cases, throughput }) => {
    const rows = cases.map((param) => {
      const id = param === '' ? group : `${group}/${param}`;
      const row = remaining.get(id);
      if (!row || row.group !== group || ('suite' in row && row.suite !== suite)) {
        throw new Error(`Expected ${suite} benchmark ${id} in group ${group}`);
      }
      if (!Number.isFinite(row.medianNs) || row.medianNs <= 0) throw new Error(`Invalid median for ${id}`);
      const rates = [row.bytes, row.mbPerSecond, row.msPerMB];
      if (throughput && !rates.every((value) => Number.isFinite(value) && value > 0)) {
        throw new Error(`Invalid throughput for ${id}`);
      }
      remaining.delete(id);
      return { suite, ...row };
    });
    return { title, rows, throughput };
  });
  if (remaining.size) throw new Error(`Unclassified benchmarks: ${[...remaining.keys()].join(', ')}`);
  return sections;
}
