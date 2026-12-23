import { createHash } from 'node:crypto';
import { readdir, readFile } from 'node:fs/promises';
import { basename, join } from 'node:path';

interface CorpusDocument {
  source: string;
  domain: string;
  split: string;
  samples: [kind: string, text: string][];
}

/** Count documents before flattening their samples. Fixtures are added separately by the trainer. */
export function summarizeCorpus(documents: CorpusDocument[]) {
  const domains = Map.groupBy(documents, ({ domain }) => domain);
  const groupSizes = new Set([...domains.values()].map((group) => group.length));
  const languages = [...domains.keys()].filter((name) => name.startsWith('wiki-')).map((name) => name.slice(5));
  const sources = Map.groupBy(documents, ({ domain }) => (domain.startsWith('wiki-') ? 'wikipedia' : domain));
  const kinds = new Map<string, number>();
  const lengths = { short: 0, medium: 0, long: 0 };
  let maxLength = 0;
  for (const { samples } of documents) {
    for (const [kind, text] of samples) {
      kinds.set(kind, (kinds.get(kind) ?? 0) + 1);
      const length = Array.from(text).length;
      maxLength = Math.max(maxLength, length);
      lengths[length <= 32 ? 'short' : length <= 127 ? 'medium' : 'long']++;
    }
  }

  function counts(rows: CorpusDocument[]) {
    return { documents: rows.length, samples: rows.reduce((sum, row) => sum + row.samples.length, 0) };
  }

  return {
    ...counts(documents),
    groups: domains.size,
    documentsPerGroup: groupSizes.size === 1 ? [...groupSizes][0] : undefined,
    languages,
    kinds: [...kinds].sort((a, b) => b[1] - a[1]),
    lengths,
    maxLength,
    sources: [...sources].map(([name, rows]) => ({ name, ...counts(rows) })).sort((a, b) => b.samples - a.samples),
    splits: ['train', 'validation', 'calibration', 'test'].map((name) => ({
      name,
      ...counts(documents.filter(({ split }) => split === name)),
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
