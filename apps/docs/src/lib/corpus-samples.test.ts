import assert from 'node:assert/strict';
import { readdir, readFile } from 'node:fs/promises';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { readCorpus, summarizeCorpus } from '../../plugins/corpus.ts';
import { readCorpusSamples } from '../../plugins/vite/corpus-samples.ts';
import { readEstimatorCatalog } from '../../plugins/vite/estimator-models.ts';

const corpus = new URL('../../../../crates/stopdividingbyfour-train/data/corpus/', import.meta.url);
const { samples } = await readCorpusSamples();

test('training diagrams count whole documents, individual samples and Unicode code points', () => {
  const summary = summarizeCorpus([
    {
      source: 'a',
      domain: 'wiki-en',
      split: 'train',
      samples: [
        ['title', '🌍'.repeat(32)],
        ['excerpt', 'a'.repeat(33)],
      ],
    },
    { source: 'b', domain: 'wiki-ko', split: 'test', samples: [['excerpt', '나'.repeat(127)]] },
    { source: 'c', domain: 'wiki-ko', split: 'test', samples: [['excerpt', '다'.repeat(128)]] },
  ]);
  assert.equal(summary.groups, 2);
  assert.equal(summary.documentsPerGroup, undefined);
  assert.deepEqual(summary.sources, [{ name: 'wikipedia', documents: 3, samples: 4 }]);
  assert.deepEqual(summary.splits[0], { name: 'train', documents: 1, samples: 2 });
  assert.deepEqual(summary.lengths, { short: 1, medium: 2, long: 1 });
});

test('every corpus file contributes one sample from the test split', async () => {
  const files = (await readdir(corpus)).filter((name) => name.endsWith('.jsonl'));
  assert.deepEqual(samples.map(({ id }) => id + '.jsonl').toSorted(), files.toSorted());
  for (const { id, text, source } of samples) {
    const documents = (await readFile(new URL(id + '.jsonl', corpus), 'utf8'))
      .split('\n')
      .filter(Boolean)
      .map((line) => JSON.parse(line));
    const document = documents.find((entry) => entry.samples.some((sample: string[]) => sample[1] === text));
    assert.equal(document?.split, 'test', id);
    assert.match(source.href, /^https:\/\//);
  }
});

test('exact counts belong to the sample they are shown with', async () => {
  const { documents } = await readCorpus(fileURLToPath(corpus));
  const texts = documents.filter((doc) => doc.split === 'test').flatMap((doc) => doc.samples.map(([, text]) => text));
  const { catalog } = await readEstimatorCatalog();
  for (const [tokenizer, estimator] of Object.entries(catalog.estimators)) {
    if (estimator.kind === 'single-user') continue;
    const path = new URL(`../labels/${estimator.id}.json`, corpus);
    const { counts } = JSON.parse(await readFile(path, 'utf8'));
    for (const { id, text, exact } of samples) {
      const index = texts.indexOf(text);
      assert(index >= 0, id);
      assert.equal(exact[tokenizer], counts.test[index], `${id} ${tokenizer}`);
    }
  }
  for (const { exact } of samples) assert.equal(exact['llama3.3'], exact.llama3);
});
