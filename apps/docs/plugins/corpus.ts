import { createHash } from 'node:crypto';
import { readdir, readFile } from 'node:fs/promises';
import { basename, join } from 'node:path';

interface CorpusDocument {
  source: string;
  domain: string;
  split: string;
  samples: [kind: string, text: string][];
}

function counts(rows: CorpusDocument[]) {
  return { documents: rows.length, samples: rows.reduce((sum, row) => sum + row.samples.length, 0) };
}

// Keep the excerpt ceiling visible even when complete prompts extend beyond it.
const excerptLimit = 950;
const upperBounds = [32, 127, 255, 511, excerptLimit, 2048, 4096];

function distribution(documents: CorpusDocument[]) {
  const sources = Map.groupBy(documents, ({ domain }) => (domain.startsWith('wiki-') ? 'wikipedia' : domain));
  const editions = Map.groupBy(sources.get('wikipedia') ?? [], ({ domain }) => domain.slice(5));
  const bands = Array.from({ length: upperBounds.length + 1 }, () => ({
    samples: 0,
    kinds: {} as Record<string, number>,
  }));
  const beyondExcerpt: Record<string, number> = {};
  const kinds = new Map<string, number>();
  let maxLength = 0;
  for (const { domain, samples } of documents) {
    for (const [kind, text] of samples) {
      kinds.set(kind, (kinds.get(kind) ?? 0) + 1);
      const length = Array.from(text).length;
      maxLength = Math.max(maxLength, length);
      const index = upperBounds.findIndex((bound) => length <= bound);
      const band = bands[index === -1 ? upperBounds.length : index]!;
      band.samples++;
      band.kinds[kind] = (band.kinds[kind] ?? 0) + 1;
      if (length > excerptLimit) beyondExcerpt[domain] = (beyondExcerpt[domain] ?? 0) + 1;
    }
  }

  return {
    ...counts(documents),
    editions: Object.fromEntries([...editions].map(([language, rows]) => [language, counts(rows)])),
    kinds: [...kinds].sort((a, b) => b[1] - a[1]),
    bands,
    beyondExcerpt,
    maxLength,
    sources: Object.fromEntries([...sources].map(([name, rows]) => [name, counts(rows)])),
  };
}

/** Count documents before flattening their samples. Fixtures are added separately by the trainer. */
export function summarizeCorpus(documents: CorpusDocument[]) {
  const domains = Map.groupBy(documents, ({ domain }) => domain);
  const groupSizes = new Set([...domains.values()].map((group) => group.length));
  const all = distribution(documents);
  const names = new Intl.DisplayNames('en', { type: 'language' });
  return {
    ...all,
    languages: Object.keys(all.editions)
      .map((code) => ({ code, name: names.of(code) ?? code }))
      .sort((a, b) => a.name.localeCompare(b.name, 'en')),
    excerptLimit,
    upperBounds,
    groups: domains.size,
    documentsPerGroup: groupSizes.size === 1 ? [...groupSizes][0] : undefined,
    splits: ['train', 'validation', 'calibration', 'test'].map((name) => ({
      name,
      ...distribution(documents.filter(({ split }) => split === name)),
    })),
  };
}

const sha256 = (text: string) => createHash('sha256').update(text).digest('hex');

/** Labels use the trainer's source-hash order and digest of the original JSON lines. */
export async function readCorpus(directory: string) {
  const files = (await readdir(directory))
    .filter((name) => name.endsWith('.jsonl'))
    .toSorted()
    .map((name) => join(directory, name));
  const documents: (CorpusDocument & { id: string; line: string; order: string })[] = [];
  for (const file of files) {
    for (const line of (await readFile(file, 'utf8')).split('\n')) {
      if (!line.trim()) continue;
      const document: CorpusDocument = JSON.parse(line);
      documents.push({ ...document, id: basename(file, '.jsonl'), line, order: sha256(document.source) });
    }
  }
  documents.sort((a, b) => (a.order < b.order ? -1 : a.order > b.order ? 1 : 0));
  const digest = sha256(documents.map(({ line }) => `${line}\n`).join(''));
  return { documents, digest, files };
}
