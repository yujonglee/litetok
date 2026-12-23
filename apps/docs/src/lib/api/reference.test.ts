import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { Reference } from '@stopdividingbyfour/doc-typescript/schema';
import { linkCode, linkTo } from './reference.ts';

const member = (name: string) => ({ name, kind: 'method' as const, signature: name, doc: name });
const python: Reference = {
  language: 'python',
  package: 'example',
  symbols: [
    { name: 'Counter', group: 'classes', signature: 'Counter', doc: 'Counts.', members: [member('count_all')] },
  ],
};
const typescript: Reference = {
  language: 'typescript',
  package: 'example',
  symbols: [
    {
      name: 'Counter',
      group: 'types',
      signature: 'Counter',
      doc: 'Counts.',
      members: [member('countAll'), member('reset')],
    },
  ],
};

test('code in docs links to public names only', () => {
  assert.equal(
    linkCode('<code>Counter.reset()</code> <code>Counter</code> <code>null</code>', typescript, 'Counter'),
    '<a href="/docs/typescript/#Counter.reset"><code>Counter.reset()</code></a> <code>Counter</code> <code>null</code>',
  );
});

test('a missing member of a public symbol fails', () => {
  assert.throws(() => linkTo(python, 'Counter.missing'), /no Counter\.missing/);
});
