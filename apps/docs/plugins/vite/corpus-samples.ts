import { createHash } from 'node:crypto';
import { readdir, readFile } from 'node:fs/promises';
import { basename, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import type { Plugin } from 'vite';
import type { CorpusSample } from '../../src/lib/corpus-samples.ts';
import { readEstimatorCatalog } from './estimator-models.ts';

const data = fileURLToPath(new URL('../../../../crates/stopdividingbyfour-train/data/', import.meta.url));
const suffix = '?samples';
const targetChars = 250;
const labels: Record<string, string> = { javascript: 'JavaScript', json: 'JSON' };

/** A line of `data/corpus/*.jsonl`. */
interface CorpusDocument {
  source: string;
  split: string;
  samples: [kind: unknown, text: string][];
}

/** `data/labels/*.json`. */
interface CorpusLabels {
  corpus_sha256: string;
  counts: { test: number[] };
}

const sha256 = (text: string) => createHash('sha256').update(text).digest('hex');
const chars = (text: string) => Array.from(text).length;

function describeSource(source: string): CorpusSample['source'] {
  const [url = '', member] = source.split('#');
  const [dataset = '', row] = url.split('/resolve/');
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
  const documents: (CorpusDocument & { id: string; line: string; order: string })[] = [];
  for (const file of (await readdir(join(data, 'corpus'))).filter((name) => name.endsWith('.jsonl')).toSorted()) {
    const path = join(data, 'corpus', file);
    files.push(path);
    for (const line of (await readFile(path, 'utf8')).split('\n').filter(Boolean)) {
      const document: CorpusDocument = JSON.parse(line);
      documents.push({ ...document, id: basename(file, '.jsonl'), line, order: sha256(document.source) });
    }
  }
  // Labels are indexed by the trainer's order: documents sorted by the hash of their source.
  documents.sort((a, b) => (a.order < b.order ? -1 : 1));
  const digest = sha256(documents.map(({ line }) => `${line}\n`).join(''));

  const picked = new Map<string, { distance: number; index: number; source: string; text: string }>();
  let index = 0;
  for (const { id, source, split, samples } of documents) {
    if (split !== 'test') continue;
    for (const [, text] of samples) {
      const distance = Math.abs(chars(text) - targetChars);
      if (distance < (picked.get(id)?.distance ?? Infinity)) picked.set(id, { distance, index, source, text });
      index++;
    }
  }

  const counts: Record<string, number[]> = {};
  const byEstimator = new Map<string, number[]>();
  for (const [tokenizer, { id, kind }] of Object.entries(catalog.estimators)) {
    if (kind === 'single-user') continue;
    let test = byEstimator.get(id);
    if (!test) {
      const path = join(data, 'labels', `${id}.json`);
      files.push(path);
      const label: CorpusLabels = JSON.parse(await readFile(path, 'utf8'));
      if (label.corpus_sha256 !== digest) {
        throw new Error(`${path} does not match the corpus. Rebuild the labels as described in ${data}README.md.`);
      }
      test = label.counts.test;
      byEstimator.set(id, test);
    }
    counts[tokenizer] = test;
  }

  const samples: CorpusSample[] = [...picked]
    .map(([id, sample]) => ({
      id,
      label: labels[id] ?? id.slice(0, 1).toUpperCase() + id.slice(1),
      text: sample.text,
      source: describeSource(sample.source),
      exact: Object.fromEntries(Object.entries(counts).map(([tokenizer, test]) => [tokenizer, test[sample.index]!])),
    }))
    .toSorted((a, b) => a.label.localeCompare(b.label, 'en'));
  return { samples, files };
}

export function corpusSamples(): Plugin {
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
