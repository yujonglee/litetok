import { execFileSync } from 'node:child_process';
import { cpus } from 'node:os';
import { resolve } from 'node:path';

export function measureRequestLocal(tokenizer, model) {
  const targets = [
    ['run', '-p', 'stopdividingbyfour-bench'],
    [
      '+nightly',
      '-Zprofile-rustflags',
      'run',
      '--manifest-path',
      'crates/stopdividingbyfour-bench/gigatoken/Cargo.toml',
    ],
  ];
  const samples = targets.flatMap((target) => {
    const output = execFileSync(
      'cargo',
      [
        ...target,
        '--locked',
        '--release',
        '--example',
        'request_local',
        '--',
        '--tokenizer',
        tokenizer,
        '--model',
        resolve(model),
      ],
      { encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'] },
    );
    return output
      .trim()
      .split('\n')
      .map((line) => JSON.parse(line));
  });
  for (const row of samples.filter((r) => r.engine === 'tokie')) {
    const other = samples.find((r) => r.engine === 'gigatoken' && row.max_bytes === r.max_bytes);
    if (row.token_sum !== other?.token_sum) throw new Error('Request-local exact token totals disagree');
  }
  return { measuredAt: new Date().toISOString(), cpu: cpus()[0].model, tokenizer, samples };
}
