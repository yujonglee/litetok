// Refresh the published snapshot explicitly. The Astro build only reads it.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { arch, cpus, tmpdir, type, release } from 'node:os';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parse } from 'smol-toml';
import { engineVersions, readModel } from '../plugins/benchmark-inputs.ts';
import { readCorpus } from '../plugins/corpus.ts';
import { captureProvenance } from './provenance.mjs';
import { measureRequestLocal } from './request-local.mjs';

process.chdir(fileURLToPath(new URL('../../..', import.meta.url)));
const tokenizer = 'llama3';
const source = parse(
  readFileSync(`crates/stopdividingbyfour-registry/tokenizers/${tokenizer}/tokenizer.toml`, 'utf8'),
).source;
const train = 'crates/stopdividingbyfour-train';
function readOption(flag, envName, fallback) {
  const index = process.argv.indexOf(flag);
  if (index < 0) return process.env[envName] || fallback;
  const value = process.argv[index + 1];
  if (!value || value.startsWith('--')) throw new Error(`Expected ${flag} <path>`);
  return value;
}

const model = readOption('--model', 'STOPDIVIDINGBYFOUR_BENCH_MODEL', `${train}/cache/${source.sha256}`);
if (!existsSync(model))
  throw new Error(`Missing tokenizer.json at ${model}. Pass --model <path> or set STOPDIVIDINGBYFOUR_BENCH_MODEL.`);
if (createHash('sha256').update(readFileSync(model)).digest('hex') !== source.sha256)
  throw new Error(`Expected the registry-pinned ${tokenizer} tokenizer.json`);

const { report, inputs } = readModel(tokenizer);
const provenance = captureProvenance(inputs);
const versions = engineVersions();
const corpusDir = readOption('--corpus', 'STOPDIVIDINGBYFOUR_CORPUS', `${train}/data/corpus`);
const { documents, digest } = await readCorpus(corpusDir);
if (digest !== provenance.corpusSha256) throw new Error('Held-out corpus does not match the shipped model');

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
    const rows = run(engine, ['--bytes', String(size), '--case', 'varied']);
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

const passages = documents
  .filter((doc) => doc.split === 'test')
  .flatMap((doc) => doc.samples.map(([, text]) => text))
  .filter((text) => [...text].length >= 128);
const heldOut = {
  corpusSha256: digest,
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

const snapshot = {
  schemaVersion: 1,
  provenance,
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
  requestLocal: measureRequestLocal(tokenizer, model),
};
const outPath = 'apps/docs/data/bench.json';
const temporaryPath = `${outPath}.${process.pid}.tmp`;
writeFileSync(temporaryPath, JSON.stringify(snapshot, null, 2) + '\n');
renameSync(temporaryPath, outPath);
