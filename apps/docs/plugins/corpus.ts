import { createHash } from 'node:crypto';
import { readdir, readFile } from 'node:fs/promises';
import { basename, join } from 'node:path';

interface CorpusDocument {
  source: string;
  split: string;
  samples: [kind: unknown, text: string][];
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
