import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { parse } from 'smol-toml';

const spec = readFileSync(new URL('../SCHEMA.md', import.meta.url), 'utf8').replaceAll('\r\n', '\n');

function example(label: string, language: string) {
  const marker = `<!-- ${label} -->\n` + '```' + language + '\n';
  const start = spec.indexOf(marker);
  assert.notEqual(start, -1, `Missing ${label} example`);
  const end = spec.indexOf('\n```', start + marker.length);
  assert.notEqual(end, -1, `Unterminated ${label} example`);
  return spec.slice(start + marker.length, end);
}

test('the proposed Astra group compiles to the documented model and shared profile', () => {
  // Convert TOML's null-prototype tables to ordinary JSON records.
  const family = structuredClone(parse(example('family', 'toml')));
  const [group] = family.group as {
    models: string[];
    source: string;
    requests: Record<string, string>;
    count_api: unknown;
    exact: string;
  }[];
  assert.ok(group);
  assert.deepEqual(group.count_api, { provider: 'openai', probe: 'measured' });
  const sources = family.sources as Record<string, { kind: string }>;
  assert.equal(sources[group.source]?.kind, 'count_match');
  assert.equal(group.exact, 'unsupported');
  assert.equal(group.requests.chat, group.requests.responses);
  const profiles = family.profiles as Record<string, { kind: string; params: { first_user: number } }>;
  const id = group.requests.responses;
  assert.ok(id);
  const profile = profiles[id];
  assert.ok(profile);
  assert.equal(profile.kind, 'openai');
  assert.equal(profile.params.first_user, 6);
  assert.deepEqual(JSON.parse(example('projection', 'json')), {
    models: [
      {
        id: group.models[0],
        tokenizer: 'o200k_base',
        reason: 'matching_raw_counts',
        exact: group.exact,
        requests: group.requests,
        count_api: group.count_api,
      },
    ],
    profiles: [{ id, ...profile }],
  });
});

test('the proposed fit digest covers the trained baseline and little-endian weights', () => {
  const fit = JSON.parse(example('fit', 'json'));
  const weights = Buffer.alloc(92);
  assert.equal(fit.bits.length, 23);
  fit.bits.forEach((bits: number, i: number) => weights.writeUInt32LE(bits, 4 * i));

  function digest() {
    // The vector only contains ASCII keys and integer values in its training record.
    const metadata = ['fit-v1', fit.id, fit.contract, fit.source_sha256, fit.training];
    const canonical = JSON.stringify(metadata, (_, value) => {
      if (value === null || typeof value !== 'object' || Array.isArray(value)) return value;
      return Object.fromEntries(
        Object.keys(value)
          .sort()
          .map((key) => [key, value[key]]),
      );
    });
    return createHash('sha256').update(canonical).update(weights).digest('hex');
  }

  assert.equal(digest(), fit.fit_sha256);
  weights.writeUInt32LE(0, 0);
  assert.notEqual(digest(), fit.fit_sha256);
  weights.writeUInt32LE(fit.bits[0], 0);
  fit.training.single_user_request.trained.reply++;
  assert.notEqual(digest(), fit.fit_sha256);
});
