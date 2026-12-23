import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { domain, snapshotContract, snapshotPath } from '../config.ts';
import { currentSnapshot, latest, readSnapshot } from './registry.ts';

type MediaEntry = { formula: { type: string } };
type Framing = { tools: Record<string, number> };
type Snapshot = {
  schema_major: number;
  version: number;
  request_rule: string;
  media_rule: string;
  tokenizers: { id: string; family: string }[];
  models: { id: string; framing?: Framing }[];
  fits: { id: string; training: { single_user_request?: { trained: Framing } } }[];
  images: MediaEntry[];
  audio: MediaEntry[];
};

function formulaTypes(entries: MediaEntry[]) {
  return [...new Set(entries.map(({ formula }) => formula.type))].sort();
}

function checkContract(snapshot: Snapshot) {
  const { schema_major, request_rule, media_rule, images, audio, tokenizers, models, fits } = snapshot;
  const { tokenizerFamilies, framing, ...rules } = snapshotContract;
  const review = `Review SDK compatibility and the URL namespace with the owner before updating snapshotContract for ${snapshotPath}`;
  assert.deepEqual(
    { schema_major, request_rule, media_rule, images: formulaTypes(images), audio: formulaTypes(audio) },
    rules,
    review,
  );
  assert.equal(snapshotPath, `/v${schema_major}`, 'Align snapshotPath with the published schema_major');

  for (const { id, family } of tokenizers) {
    assert.ok(tokenizerFamilies.includes(family), `Unsupported tokenizer family ${family} for ${id}. ${review}`);
  }

  function checkFrame(frame: Framing, source: string) {
    assert.deepEqual(
      { fields: Object.keys(frame).sort(), tools: Object.keys(frame.tools).sort() },
      framing,
      `Incompatible framing for ${source}. ${review}`,
    );
  }
  for (const model of models) {
    if (model.framing) checkFrame(model.framing, `model ${model.id}`);
  }
  for (const { id, training } of fits) {
    if (training.single_user_request) checkFrame(training.single_user_request.trained, `fit ${id}`);
  }
}

test('latest matches the validated Rust catalog byte for byte', () => {
  const { json, version } = readSnapshot();
  checkContract(JSON.parse(json));
  const generated = currentSnapshot()(version);
  checkContract(JSON.parse(generated));
  assert.equal(json, generated, 'run mise exec -- pnpm nx run @stopdividingbyfour/registry-worker:snapshot');
});

function nextRevision(): Snapshot {
  const snapshot: Snapshot = JSON.parse(readSnapshot().json);
  snapshot.version++;
  return snapshot;
}

test('a data revision can add a model with existing framing fields but cannot introduce new ones', () => {
  const snapshot = nextRevision();
  const model = snapshot.models.find((entry) => entry.framing);
  assert.ok(model?.framing);
  const framing = structuredClone(model.framing);
  framing.tools.present = 42;
  snapshot.models.push({ ...model, id: 'new-model', framing });
  checkContract(snapshot);

  Object.assign(framing, { per_turn: 1 });
  assert.throws(() => checkContract(snapshot), /Incompatible framing for model new-model/);
});

test('a data revision cannot add a nested tool field to a trained frame', () => {
  const snapshot = nextRevision();
  const fit = snapshot.fits.find(({ training }) => training.single_user_request);
  assert.ok(fit?.training.single_user_request);
  fit.training.single_user_request.trained.tools.per_output = 1;
  assert.throws(() => checkContract(snapshot), /Incompatible framing for fit/);
});

test('a data revision cannot add a tokenizer family', () => {
  const snapshot = nextRevision();
  const tokenizer = snapshot.tokenizers.at(-1);
  assert.ok(tokenizer);
  tokenizer.family = 'future';
  assert.throws(() => checkContract(snapshot), /Unsupported tokenizer family future/);
});

test('only latest is published', () => {
  assert.deepEqual(readdirSync(dirname(latest)), ['latest.json']);
});

test('SDK defaults and declarations match the registry URL and download limit', () => {
  const read = (path: string) => readFileSync(join(import.meta.dirname, '../../..', path), 'utf8');
  const url = `https://${domain}${snapshotPath}`;
  const rust = read('crates/stopdividingbyfour-providers/src/registry.rs').split(/\r?\n/);
  const node = read('bindings/node/registry.js').split(/\r?\n/);
  const types = read('bindings/node/build-types.js');
  assert.ok(
    rust.includes(`pub const REGISTRY_URL: &str = "${url}";`),
    `Set REGISTRY_URL to ${url} in providers/src/registry.rs`,
  );
  assert.ok(node.includes(`const REGISTRY_URL = '${url}'`), `Set REGISTRY_URL to ${url} in bindings/node/registry.js`);
  assert.ok(types.includes('\\`' + url + '\\`'), `Document ${url} in bindings/node/build-types.js`);

  const snapshot = read('crates/stopdividingbyfour-registry/src/snapshot.rs').split(/\r?\n/);
  const limit = '4 * 1024 * 1024';
  assert.ok(snapshot.includes(`pub const MAX_BYTES: usize = ${limit};`), 'Check the 4 MiB limit in snapshot.rs');
  assert.ok(node.includes(`const maxBytes = ${limit}`), 'Check the 4 MiB limit in bindings/node/registry.js');
});

test('the published snapshot allows cross-origin reads and requires revalidation', () => {
  const path = `${snapshotPath}/latest.json`;
  const headers = readFileSync(join(import.meta.dirname, '../public/_headers'), 'utf8');
  const rules = headers.split(/\r?\n(?=\S)/).map((block) => block.trim().split(/\r?\n\s*/));
  const rule = rules.find(([route]) => route === path);
  assert.ok(rule, `Add a rule for ${path} in public/_headers`);
  assert.ok(rule.includes('Access-Control-Allow-Origin: *'), `Allow cross-origin reads for ${path}`);
  assert.ok(rule.includes('Cache-Control: no-cache'), `Require revalidation for ${path}`);
});
