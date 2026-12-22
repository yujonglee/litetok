import assert from 'node:assert/strict';
import { readdir, readFile } from 'node:fs/promises';
import { test } from 'node:test';
import { TextTokenizer } from 'stopdividingbyfour/wasm';
import { readCorpusSamples } from '../../plugins/vite/corpus-samples.ts';

const corpus = new URL('../../../../crates/stopdividingbyfour-train/data/corpus/', import.meta.url);
const { samples } = await readCorpusSamples();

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

test('exact counts belong to the sample they are shown with', () => {
  for (const { id, text, exact } of samples) {
    assert.deepEqual(Object.keys(exact).toSorted(), [
      'cl100k_base',
      'devstral-small-2505',
      'devstral-small-2507',
      'gemma4-json',
      'grok-4.20',
      'grok-4.7',
      'llama3',
      'llama3.3',
      'magistral-small-2506',
      'magistral-small-2509',
      'mistral-large-4',
      'mistral-nemo',
      'mistral-small-3.2',
      'mistral-sp-v1',
      'mistral-sp-v2',
      'mistral-sp-v3',
      'mistral-sp-v7',
      'mistral-tekken-v3',
      'muse-spark',
      'nemochonk',
      'o200k_base',
      'pixtral-12b',
      'qwen3',
      'qwen3.5',
      'qwen4-compat',
      'voxtral-small',
    ]);
    assert.equal(exact['llama3.3'], exact.llama3);
    for (const [tokenizer, count] of Object.entries(exact)) {
      const error = Math.abs(new TextTokenizer(tokenizer).countEstimate(text) - count) / count;
      assert(error < 0.35, `${id} ${tokenizer}: ${error}`);
    }
  }
});
