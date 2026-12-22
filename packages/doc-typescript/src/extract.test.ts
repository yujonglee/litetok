import assert from 'node:assert/strict';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { extract } from './extract.ts';

async function extracted(declarations: string) {
  const directory = await mkdtemp(join(tmpdir(), 'doc-typescript-'));
  try {
    await writeFile(join(directory, 'index.d.ts'), declarations);
    await writeFile(join(directory, 'tsconfig.json'), '{"files":["index.d.ts"],"compilerOptions":{"types":[]}}');
    return await extract(join(directory, 'index.d.ts'), join(directory, 'tsconfig.json'), 'fixture');
  } finally {
    await rm(directory, { recursive: true });
  }
}

const counter = `/** Counts with {@link size}. */
export declare class Counter {
  /** Makes one. */
  constructor(name: string)
  /** The name. */
  get name(): string
}
/** The size. */
export declare function size(options: {
  /** The text. */
  text: string
}): number
`;

test('declarations keep their source text and docs', async () => {
  const { symbols } = await extracted(counter);
  assert.deepEqual(symbols, [
    {
      name: 'Counter',
      group: 'classes',
      signature: 'class Counter',
      doc: 'Counts with `size`.',
      members: [
        { name: 'constructor', kind: 'constructor', signature: 'constructor(name: string)', doc: 'Makes one.' },
        { name: 'name', kind: 'property', signature: 'get name(): string', doc: 'The name.' },
      ],
    },
    {
      name: 'size',
      group: 'functions',
      signature: 'function size(options: {\n  /** The text. */\n  text: string\n}): number',
      doc: 'The size.',
      members: [],
    },
  ]);
});

for (const [name, declarations, problem] of [
  ['an undocumented export', counter.replace('/** The size. */\n', ''), /size .*does not have any documentation/],
  [
    'an undocumented member',
    counter.replace('  /** The name. */\n', ''),
    /Counter\.name .*does not have any documentation/,
  ],
  ['a broken link', counter.replace('{@link size}', '{@link missing}'), /Failed to resolve link to "missing"/],
] as const) {
  test(`${name} fails`, async () => {
    await assert.rejects(extracted(declarations), problem);
  });
}
