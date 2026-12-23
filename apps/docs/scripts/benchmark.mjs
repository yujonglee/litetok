// Refresh the published snapshot explicitly. The Astro build only reads it.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdtempSync, readdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { arch, cpus, tmpdir, type, release } from 'node:os';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parse } from 'smol-toml';
import { measureRequestLocal } from './request-local.mjs';
import { measureGrowing } from './growing.mjs';

process.chdir(fileURLToPath(new URL('../../..', import.meta.url)));
const tokenizer = 'llama3';
const source = parse(
  readFileSync(`crates/stopdividingbyfour-registry/tokenizers/${tokenizer}/tokenizer.toml`, 'utf8'),
).source;
function readOption(flag, envName, description) {
  const index = process.argv.indexOf(flag);
  const value = (index >= 0 ? process.argv[index + 1] : undefined) ?? process.env[envName];
  if (!value) {
    throw new Error(`Missing ${description}. Pass ${flag} <path> or set ${envName}.`);
  }
  return value;
}

const model = readOption(
  '--model',
  'STOPDIVIDINGBYFOUR_BENCH_MODEL',
  `tokenizer.json matching sha256 ${source.sha256}`,
);
if (createHash('sha256').update(readFileSync(model)).digest('hex') !== source.sha256)
  throw new Error(`Expected the registry-pinned ${tokenizer} tokenizer.json`);

const giga = 'crates/stopdividingbyfour-bench/gigatoken';
const rounds = 3;
const requests = 1000;
const sizes = [256, 4096, 16384];
const cacheBytes = 4096;
const loadBytes = 16384;
const workUs = 500;
const rates = [800, 1750];
const engines = ['stopdividingbyfour', 'hf', 'tokie', 'gigatoken'];
const cpu = [];
const load = [];

function binary(args, name) {
  const output = execFileSync('cargo', [...args, '--locked', '--release', '--message-format=json'], {
    encoding: 'utf8',
    maxBuffer: 16 << 20,
    stdio: ['ignore', 'pipe', 'inherit'],
  });
  const messages = output
    .trim()
    .split('\n')
    .map((line) => JSON.parse(line));
  const artifact = messages.find((row) => row.executable && row.target.name === name);
  if (!artifact) throw new Error(`Cargo did not produce ${name}`);
  return artifact.executable;
}
const stable = binary(['build', '-p', 'stopdividingbyfour-bench'], 'stopdividingbyfour-bench');
const nightly = binary(
  ['+nightly', '-Zprofile-rustflags', 'build', '--manifest-path', giga + '/Cargo.toml'],
  'stopdividingbyfour-bench-gigatoken',
);

function run(engine, args, count = requests) {
  console.error(engine, ...args);
  const file = ['hf', 'tokie', 'gigatoken'].includes(engine) ? ['--model', resolve(model)] : [];
  const output = execFileSync(
    engine === 'gigatoken' ? nightly : stable,
    [
      '--engine',
      engine,
      '--tokenizer',
      tokenizer,
      ...file,
      '--requests',
      String(count),
      '--rounds',
      String(rounds),
      ...args,
    ],
    { encoding: 'utf8' },
  );
  return output
    .trim()
    .split('\n')
    .map((line) => JSON.parse(line));
}

for (const engine of engines) {
  for (const size of sizes) {
    const rows = run(engine, ['--bytes', String(size), '--case', size === cacheBytes ? 'all' : 'varied']);
    for (const r of rows)
      cpu.push({
        engine,
        bytes: size,
        case: r.case,
        round: r.round,
        inputBytes: r.bytes,
        cpuMsPerMB: r.cpu_ms_per_mb,
        mbPerSecond: r.mb_per_s,
        tokenSum: r.token_sum,
      });
  }
}

const report = JSON.parse(
  readFileSync(`crates/stopdividingbyfour-registry/tokenizers/${tokenizer}/generated/report.json`, 'utf8'),
);
// Same order and digest as stopdividingbyfour-dataset: documents sorted by the SHA-256 of their source.
const sha256 = (data) => createHash('sha256').update(data).digest('hex');
const corpusDir = readOption('--corpus', 'STOPDIVIDINGBYFOUR_CORPUS', 'held-out corpus directory');
const lines = readdirSync(corpusDir)
  .filter((name) => name.endsWith('.jsonl'))
  .flatMap((name) => readFileSync(resolve(corpusDir, name), 'utf8').split('\n'))
  .filter((line) => line.trim())
  .map((line) => ({ line, doc: JSON.parse(line) }))
  .map((entry) => ({ ...entry, order: sha256(entry.doc.source) }))
  .sort((a, b) => (a.order < b.order ? -1 : 1));
if (sha256(lines.map((entry) => entry.line + '\n').join('')) !== report.corpus)
  throw new Error('Held-out corpus does not match the shipped model');
const passages = lines
  .map((entry) => entry.doc)
  .filter((doc) => doc.split === 'test')
  .flatMap((doc) => doc.samples.map(([, text]) => text))
  .filter((text) => [...text].length >= 128);
const heldOut = {
  corpusSha256: report.corpus,
  split: 'test',
  minCodePoints: 128,
  requests: passages.length,
  inputBytes: passages.reduce((n, text) => n + Buffer.byteLength(text), 0),
  samples: [],
};
const scratch = mkdtempSync(resolve(tmpdir(), 'stopdividingbyfour-bench-'));
try {
  const path = resolve(scratch, 'passages.jsonl');
  writeFileSync(path, passages.map((s) => JSON.stringify(s)).join('\n') + '\n', { mode: 0o600 });
  const maxBytes = Math.max(...passages.map((s) => Buffer.byteLength(s)));
  for (const engine of engines) {
    for (const scenario of ['varied', 'replay']) {
      for (const r of run(
        engine,
        ['--input', path, '--bytes', String(maxBytes), '--case', scenario],
        passages.length,
      )) {
        if (r.bytes !== heldOut.inputBytes) throw new Error('Held-out passage bytes changed');
        heldOut.samples.push({
          engine,
          case: scenario,
          round: r.round,
          cpuMsPerMB: r.cpu_ms_per_mb,
          mbPerSecond: r.mb_per_s,
          tokenSum: r.token_sum,
        });
      }
    }
  }
} finally {
  rmSync(scratch, { recursive: true, force: true });
}
if (new Set(heldOut.samples.filter((r) => r.engine !== 'stopdividingbyfour').map((r) => r.tokenSum)).size !== 1)
  throw new Error('Exact counts disagree on held-out passages');

for (const rps of rates) {
  for (const engine of ['noop', 'stopdividingbyfour', 'gigatoken']) {
    const rows = run(engine, [
      '--case',
      'varied',
      '--bytes',
      String(loadBytes),
      '--work-us',
      String(workUs),
      '--rps',
      String(rps),
    ]);
    for (const r of rows)
      load.push({
        engine,
        rps,
        round: r.round,
        cpuPercent: r.cpu_pct_one_core,
        achievedRps: r.requests_per_s,
        p99Ms: r.latency_us.p99 / 1000,
      });
  }
}

// Detect mismatched vocabularies or accidental workload changes before publishing.
for (const row of cpu.filter((row) => row.engine !== 'stopdividingbyfour')) {
  const reference = cpu.find(
    (r) => r.engine === 'hf' && r.bytes === row.bytes && r.case === row.case && r.round === row.round,
  );
  if (!reference || reference.tokenSum !== row.tokenSum || reference.inputBytes !== row.inputBytes)
    throw new Error(`Count mismatch for ${row.engine}, ${row.case}, ${row.bytes} B`);
}

const versions = {};
for (const [file, names] of [
  ['Cargo.lock', ['stopdividingbyfour', 'tokenizers', 'tokie']],
  [giga + '/Cargo.lock', ['gigatoken']],
]) {
  for (const pkg of parse(readFileSync(file, 'utf8')).package.filter((p) => names.includes(p.name))) {
    versions[pkg.name] = { version: pkg.version, ...(pkg.name === 'gigatoken' && { source: pkg.source }) };
  }
}
const snapshot = {
  schemaVersion: 1,
  measuredAt: new Date().toISOString(),
  host: { cpu: cpus()[0].model, arch: arch(), os: type(), kernel: release() },
  toolchains: {
    stable: execFileSync('rustc', ['-V'], { encoding: 'utf8' }).trim(),
    nightly: execFileSync('rustc', ['+nightly', '-V'], { encoding: 'utf8' }).trim(),
  },
  versions,
  tokenizer,
  source,
  estimator: `${report.fit.weights}-weight model`,
  protocol: {
    rounds,
    requests,
    sizes,
    cacheBytes,
    loadBytes,
    workUs,
    rates,
    engines,
    input:
      'Deterministic mixed-text prompts generated by stopdividingbyfour-bench. Each case and round starts with a new tokenizer.',
    aggregation:
      'Median of per-round metrics. p99 is measured from scheduled arrival through completion on a single worker.',
  },
  cpu,
  heldOut,
  load,
  growing: measureGrowing(tokenizer, model),
  requestLocal: measureRequestLocal(tokenizer, model),
};
const outPath = 'apps/docs/data/bench.json';
const temporaryPath = `${outPath}.${process.pid}.tmp`;
writeFileSync(temporaryPath, JSON.stringify(snapshot, null, 2) + '\n');
renameSync(temporaryPath, outPath);
