import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { Reference } from '@stopdividingbyfour/doc-typescript/schema';
import { counterpart, linkCode, linkTo } from './reference.ts';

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

test('matching names link to each other across case styles and groups', () => {
  assert.deepEqual(counterpart(python, 'Counter.countAll'), {
    label: 'Counter.count_all',
    href: '/api/python/#Counter.count_all',
  });
  assert.equal(counterpart(typescript, 'Counter')?.href, '/api/typescript/#Counter');
  assert.equal(counterpart(python, 'Counter.reset'), undefined);
});

test('a function does not match a class of the same name', () => {
  const [counter] = python.symbols;
  const other: Reference = { ...python, symbols: [counter!, { ...counter!, name: 'count_er', group: 'functions' }] };
  assert.equal(counterpart(other, 'countEr')?.href, '/api/python/#count_er');
  assert.equal(counterpart(other, 'Counter')?.href, '/api/python/#Counter');
});

test('code in docs links to public names only', () => {
  assert.equal(
    linkCode('<code>Counter.reset()</code> <code>Counter</code> <code>null</code>', typescript, 'Counter'),
    '<a href="/api/typescript/#Counter.reset"><code>Counter.reset()</code></a> <code>Counter</code> <code>null</code>',
  );
});

test('a missing member of a public symbol fails', () => {
  assert.throws(() => linkTo(python, 'Counter.missing'), /no Counter\.missing/);
});
