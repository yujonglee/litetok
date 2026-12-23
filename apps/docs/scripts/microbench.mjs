// Capture the regression targets in a fresh Criterion directory on a quiet host.
import { execFileSync } from 'node:child_process';
import { globSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { arch, cpus, platform, release, tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { readModel } from '../plugins/benchmark-inputs.ts';
import { groupBenchmarks } from '../src/microbench.mjs';
import { captureProvenance } from './provenance.mjs';

const provenance = captureProvenance(readModel('o200k_base').inputs);
const root = resolve(dirname(fileURLToPath(import.meta.url)), '../../..');
const outPath = join(root, 'apps', 'docs', 'data', 'microbench.json');
const temporaryPath = `${outPath}.${process.pid}.tmp`;
const directory = mkdtempSync(join(tmpdir(), 'stopdividingbyfour-microbench-'));

function readResult(file) {
  const meta = JSON.parse(readFileSync(file, 'utf8'));
  const estimates = JSON.parse(readFileSync(join(dirname(file), 'estimates.json'), 'utf8'));
  const medianNs = estimates.median.point_estimate;
  const bytes = meta.throughput?.Bytes ?? null;
  return {
    group: meta.group_id,
    name: meta.function_id ?? meta.group_id,
    param: meta.value_str ?? null,
    fullId: meta.full_id,
    bytes,
    medianNs,
    mbPerSecond: bytes ? bytes / (medianNs / 1e9) / 1e6 : null,
    msPerMB: bytes ? medianNs / bytes : null,
  };
}

try {
  execFileSync(
    'cargo',
    ['bench-regressions', '--', '--warm-up-time', '0.3', '--measurement-time', '0.8', '--sample-size', '20'],
    { cwd: root, env: { ...process.env, CRITERION_HOME: directory }, stdio: 'inherit' },
  );

  const results = globSync('**/new/benchmark.json', { cwd: directory }).map((file) =>
    readResult(join(directory, file)),
  );
  const benchmarks = groupBenchmarks(results).flatMap((section) => section.rows);
  benchmarks.sort((a, b) => a.suite.localeCompare(b.suite) || a.fullId.localeCompare(b.fullId));

  const rustc = execFileSync('rustc', ['--version'], { cwd: root, encoding: 'utf8' }).trim();
  const snapshot = {
    schemaVersion: 1,
    provenance,
    measuredAt: new Date().toISOString(),
    host: {
      cpu: cpus()[0]?.model ?? 'unknown',
      arch: arch(),
      os: platform(),
      kernel: release(),
    },
    rustc,
    benchmarks,
  };

  writeFileSync(temporaryPath, JSON.stringify(snapshot, null, 2) + '\n');
  renameSync(temporaryPath, outPath);
  console.log(`Wrote ${benchmarks.length} benchmarks to ${outPath}`);
} finally {
  rmSync(temporaryPath, { force: true });
  rmSync(directory, { recursive: true, force: true });
}
