// Capture a clean set of Criterion samples from each engine, run sequentially.
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { cpus, tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

export function measureGrowing(tokenizer, model) {
  const directory = mkdtempSync(join(tmpdir(), 'stopdividingbyfour-growing-'));
  const turns = [1, 8, 32, 64];
  const samples = [];
  const sampleSize = 20;
  try {
    for (const engine of ['stopdividingbyfour', 'gigatoken']) {
      const target =
        engine === 'stopdividingbyfour'
          ? ['bench', '-p', 'stopdividingbyfour-bench']
          : [
              '+nightly',
              '-Zprofile-rustflags',
              'bench',
              '--manifest-path',
              'crates/stopdividingbyfour-bench/gigatoken/Cargo.toml',
            ];
      const env = {
        ...process.env,
        CRITERION_HOME: directory,
        STOPDIVIDINGBYFOUR_BENCH_ENGINE: engine,
        STOPDIVIDINGBYFOUR_BENCH_TOKENIZER: tokenizer,
      };
      if (engine === 'gigatoken') env.STOPDIVIDINGBYFOUR_BENCH_MODEL = resolve(model);
      else delete env.STOPDIVIDINGBYFOUR_BENCH_MODEL;
      execFileSync(
        'cargo',
        [
          ...target,
          '--locked',
          '--bench',
          'count',
          '--',
          'growing',
          '--warm-up-time',
          '0.5',
          '--measurement-time',
          '1',
          '--sample-size',
          String(sampleSize),
        ],
        { env, stdio: 'inherit' },
      );
      for (const mode of engine === 'stopdividingbyfour' ? ['full', 'verified', 'append'] : ['full']) {
        for (const n of turns) {
          const file = join(directory, [engine, tokenizer, 'growing', mode].join('_'), String(n), 'new/estimates.json');
          const { median } = JSON.parse(readFileSync(file, 'utf8'));
          samples.push({ engine, mode, turns: n, medianMs: median.point_estimate / 1e6 });
        }
      }
    }
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
  return {
    measuredAt: new Date().toISOString(),
    cpu: cpus()[0].model,
    tokenizer,
    turns,
    sampleSize,
    initialBytes: 8192,
    turnBytes: 1024,
    unit: 'wall milliseconds per complete conversation',
    samples,
  };
}
