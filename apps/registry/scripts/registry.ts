import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { parse } from 'smol-toml';
import { z } from 'zod';
import { snapshotPath } from '../config.ts';

const root = join(import.meta.dirname, '../../..');
const data = join(root, 'crates/stopdividingbyfour-registry');
export const published = join(import.meta.dirname, '../public', snapshotPath);

const count = z.int().min(0).max(65_535);
const framing = z.strictObject({
  per_message: count,
  per_name: count,
  reply: count,
  system: count,
  tools: z.strictObject({
    present: count,
    present_serial: count,
    choice_any: count,
    choice_tool: count,
    single_call: count,
    parallel_turn: count,
    parallel_call: count,
    per_input: count,
  }),
});

/** What released SDKs read. A change they could not read needs a `v2` beside it. */
export const snapshotSchema = z.strictObject({
  version: z.int().positive(),
  models: z.array(z.strictObject({ id: z.string(), base: z.string(), framing })).min(1),
});
export type Snapshot = z.infer<typeof snapshotSchema>;

const tokenizer = z.object({
  source: z.object({ type: z.string(), model: z.string().optional() }),
});
const family = z.object({
  mapping: z.array(z.object({ models: z.array(z.string()).default([]), framing: framing.optional() })).default([]),
});

const readToml = (path: string): unknown => parse(readFileSync(path, 'utf8'));

function familyFile(name: string): string {
  const families = join(data, 'families');
  const kind = readdirSync(families, { withFileTypes: true }).find(
    (entry) => entry.isDirectory() && readdirSync(join(families, entry.name)).includes(`${name}.toml`),
  );
  if (!kind) throw new Error(`no family file for ${name}`);
  return join(families, kind.name, `${name}.toml`);
}

/** The models of every request estimator, from the registry's TOML files. */
export function currentModels(): Snapshot['models'] {
  const models: Snapshot['models'] = [];
  for (const entry of readdirSync(join(data, 'tokenizers'), { withFileTypes: true })) {
    if (!entry.isDirectory()) continue;
    const { source } = tokenizer.parse(readToml(join(data, 'tokenizers', entry.name, 'tokenizer.toml')));
    // Only an estimator of whole requests has models with framing.
    if (source.type !== 'single_user_counts' || source.model === undefined) continue;
    const base = source.model;
    for (const mapping of family.parse(readToml(familyFile(entry.name))).mapping) {
      for (const id of mapping.models) {
        if (!mapping.framing) throw new Error(`${id} has no framing`);
        models.push({ id, base, framing: mapping.framing });
      }
    }
  }
  return models.sort((a, b) => (a.id < b.id ? -1 : 1));
}

export function readSnapshot(name: string): Snapshot {
  return snapshotSchema.parse(JSON.parse(readFileSync(join(published, name), 'utf8')));
}

export function publishedVersions(): number[] {
  return readdirSync(published)
    .filter((name) => /^\d+\.json$/.test(name))
    .map((name) => Number.parseInt(name, 10))
    .sort((a, b) => a - b);
}
