import { createHash } from 'node:crypto';
import { readdir, readFile } from 'node:fs/promises';
import { basename, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { readEstimatorCatalog } from './estimator-models.mjs';

const data = fileURLToPath(new URL('../../../crates/stopdividingbyfour-train/data/', import.meta.url));
const suffix = '?samples';
const targetChars = 250;
const labels = { javascript: 'JavaScript', json: 'JSON' };

const sha256 = (text) => createHash('sha256').update(text).digest('hex');
const chars = (text) => Array.from(text).length;

function describeSource(source) {
  const [url, member] = source.split('#');
  const [dataset, row] = url.split('/resolve/');
  if (row) return { name: `${basename(dataset)}, CC BY-SA 3.0`, href: dataset };
  if (!member) return { name: `${decodeURIComponent(basename(url))}, Wikipedia, CC BY-SA`, href: url };

  // Archive members have no page of their own, so link the same file in the tagged repository.
  const path = member.slice(member.indexOf('/') + 1);
  const python = url.match(/\/Python-([\d.]+)\.tar\.xz$/)?.[1];
  if (python)
    return { name: `CPython ${python}, ${path}`, href: `https://github.com/python/cpython/blob/v${python}/${path}` };
  const npm = url.match(/\/npm-([\d.]+)\.tgz$/)?.[1];
  if (npm) return { name: `npm ${npm}, ${path}`, href: `https://github.com/npm/cli/blob/v${npm}/${path}` };
  if (!url.startsWith('https://')) throw new Error(`No page to credit for corpus source ${source}`);
  return { name: `${new URL(url).hostname}, ${path}`, href: url };
}

/** Picks one held-out sample per corpus file, with its exact token counts. */
export async function readCorpusSamples() {
  const { catalog, files } = await readEstimatorCatalog();
  const documents = [];
  for (const file of (await readdir(join(data, 'corpus'))).filter((name) => name.endsWith('.jsonl')).toSorted()) {
    const path = join(data, 'corpus', file);
    files.push(path);
    for (const line of (await readFile(path, 'utf8')).split('\n').filter(Boolean)) {
      const document = JSON.parse(line);
      documents.push({ ...document, id: basename(file, '.jsonl'), line, order: sha256(document.source) });
    }
  }
  // Labels are indexed by the trainer's order: documents sorted by the hash of their source.
  documents.sort((a, b) => (a.order < b.order ? -1 : 1));
  const digest = sha256(documents.map(({ line }) => `${line}\n`).join(''));

  const picked = new Map();
  let index = 0;
  for (const { id, source, split, samples } of documents) {
    if (split !== 'test') continue;
    for (const [, text] of samples) {
      const distance = Math.abs(chars(text) - targetChars);
      if (distance < (picked.get(id)?.distance ?? Infinity)) picked.set(id, { distance, index, source, text });
      index++;
    }
  }

  const counts = {};
  for (const [tokenizer, { kind }] of Object.entries(catalog.estimators)) {
    if (kind !== 'text') continue;
    const path = join(data, 'labels', `${tokenizer}.json`);
    files.push(path);
    const label = JSON.parse(await readFile(path, 'utf8'));
    if (label.corpus_sha256 !== digest) {
      throw new Error(`${path} does not match the corpus. Rebuild the labels as described in ${data}README.md.`);
    }
    counts[tokenizer] = label.counts.test;
  }

  /** @type {import('../src/lib/corpus-samples').CorpusSample[]} */
  const samples = [...picked]
    .map(([id, sample]) => ({
      id,
      label: labels[id] ?? id[0].toUpperCase() + id.slice(1),
      text: sample.text,
      source: describeSource(sample.source),
      exact: Object.fromEntries(Object.entries(counts).map(([tokenizer, test]) => [tokenizer, test[sample.index]])),
    }))
    .toSorted((a, b) => a.label.localeCompare(b.label, 'en'));
  return { samples, files };
}

export function corpusSamples() {
  return {
    name: 'corpus-samples',
    enforce: 'pre',
    async load(id) {
      if (!id.endsWith('corpus-samples.ts' + suffix)) return;
      const { samples, files } = await readCorpusSamples();
      for (const file of files) this.addWatchFile(file);
      return 'export default ' + JSON.stringify(samples);
    },
  };
}
