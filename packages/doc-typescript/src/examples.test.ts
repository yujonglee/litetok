import assert from 'node:assert/strict';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { createExamples } from './examples.ts';
import { extract } from './extract.ts';

const root = fileURLToPath(new URL('..', import.meta.url));
const reference = await extract(
  fileURLToPath(new URL('../../../bindings/node/index.d.ts', import.meta.url)),
  `${root}/tsconfig.reference.json`,
  'stopdividingbyfour',
);
const example = createExamples(root, reference);

const source = `import { TextTokenizer } from 'stopdividingbyfour';

function fits(text: string, limit: number): boolean {
  return new TextTokenizer('o200k_base').countEstimate(text) <= limit;
}

console.log(fits('Hello', 10));
`;

test('an example has every syntax and runtime', async () => {
  const { variants, api } = await example('fits', source);
  assert.deepEqual(
    variants.map(({ syntax, runtime, code }) => [syntax, runtime, code.split('\n')[0]]),
    [
      ['ts', 'wasm', "import { TextTokenizer } from 'stopdividingbyfour'; // or 'stopdividingbyfour/wasm'"],
      ['ts', 'node', "import { TextTokenizer } from 'stopdividingbyfour/node';"],
      ['js', 'wasm', "import { TextTokenizer } from 'stopdividingbyfour'; // or 'stopdividingbyfour/wasm'"],
      ['js', 'node', "import { TextTokenizer } from 'stopdividingbyfour/node';"],
    ],
  );
  assert.match(variants[0]!.code, /fits\(text: string, limit: number\): boolean/);
  assert.match(variants[2]!.code, /fits\(text, limit\) \{/);
  assert.deepEqual(api, ['TextTokenizer', 'TextTokenizer.countEstimate']);
});

test('a type error fails', async () => {
  await assert.rejects(
    example('bad', source.replace("fits('Hello', 10)", "fits('Hello', '10')")),
    /bad has type errors/,
  );
  await assert.rejects(example('bad', source.replace('countEstimate', 'count')), /'count' does not exist/);
});
