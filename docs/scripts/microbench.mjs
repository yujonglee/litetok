// Capture the Criterion microbenchmarks (`count` and `api`) into `docs/microbench.json`.
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { arch, cpus, platform, release, tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const outPath = join(root, 'docs', 'microbench.json');
const directory = mkdtempSync(join(tmpdir(), 'litetok-microbench-'));

const SUITES = ['count', 'api'];

function collect(dir, found = []) {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, entry.name);
    if (entry.isDirectory()) {
      if (entry.name === 'new') {
        try {
          const meta = JSON.parse(readFileSync(join(full, 'benchmark.json'), 'utf8'));
          const estimates = JSON.parse(readFileSync(join(full, 'estimates.json'), 'utf8'));
          found.push({ meta, estimates });
        } catch {
          // Ignore non-benchmark directories such as `report`.
        }
      } else {
        collect(full, found);
      }
    }
  }
  return found;
}

const childEnv = Object.fromEntries(
  Object.entries(process.env).filter(([key]) => !key.startsWith('LITETOK_BENCH_')),
);

try {
  const benchmarks = [];
  for (const suite of SUITES) {
    const suiteDir = join(directory, suite);
    execFileSync(
      'cargo',
      [
        'bench',
        '--locked',
        '-p',
        'litetok-bench',
        '--no-default-features',
        '--features',
        'litetok',
        '--bench',
        suite,
        '--',
        '--warm-up-time',
        '0.3',
        '--measurement-time',
        '0.8',
        '--sample-size',
        '20',
      ],
      {
        cwd: root,
        env: { ...childEnv, CRITERION_HOME: suiteDir },
        stdio: 'inherit',
      },
    );

    for (const { meta, estimates } of collect(suiteDir)) {
      const medianNs = estimates.median.point_estimate;
      const bytes = meta.throughput?.Bytes ?? null;
      const mbPerSecond = bytes ? (bytes / (medianNs / 1e9)) / 1e6 : null;
      const msPerMB = bytes ? medianNs / bytes : null;
      benchmarks.push({
        suite,
        group: meta.group_id,
        name: meta.function_id ?? meta.group_id,
        param: meta.value_str ?? null,
        fullId: meta.full_id,
        bytes,
        medianNs,
        mbPerSecond,
        msPerMB,
      });
    }
  }

  benchmarks.sort((a, b) => a.suite.localeCompare(b.suite) || a.fullId.localeCompare(b.fullId));

  const rustc = execFileSync('rustc', ['--version'], { cwd: root, encoding: 'utf8' }).trim();
  const snapshot = {
    schemaVersion: 1,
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

  writeFileSync(outPath, JSON.stringify(snapshot, null, 2) + '\n');
  console.log(`Wrote ${benchmarks.length} benchmarks to ${outPath}`);
} finally {
  rmSync(directory, { recursive: true, force: true });
}
