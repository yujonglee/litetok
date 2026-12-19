import assert from 'node:assert/strict';
import { test } from 'node:test';
import { javascriptKernel } from './javascript.ts';

class Square {
  side: number;
  constructor(side: number) {
    this.side = side;
  }
  area() {
    return this.side ** 2;
  }
}

function fail(reason: string): never {
  throw new RangeError(reason);
}

const shapes = { Square, fail, names: () => ['square'] };
const sides = { default: [1, 2, 3] };
const run = javascriptKernel({ shapes, 'shapes/all': shapes, './sides.json': sides });

test('a trailing expression is the result of the cell', async () => {
  const lines = await run(`import { Square } from 'shapes';

const square = new Square(3);
square.area();`);
  assert.deepEqual(lines, [{ kind: 'result', text: '9' }]);
});

test('console output comes before the result, and imports bind wherever they are written', async () => {
  const lines = await run(`console.log('names', names().length > 0);
import { names, Square as S } from 'shapes/all';
await Promise.resolve();
String(new S(2).area());`);
  assert.deepEqual(lines, [
    { kind: 'log', text: 'names true' },
    { kind: 'result', text: '"4"' },
  ]);
});

test('a namespace import exposes the whole module', async () => {
  const lines = await run(`import * as all from 'shapes';\nall.names();`);
  assert.deepEqual(lines, [{ kind: 'result', text: '["square"]' }]);
});

test('an error a module throws shows after the output printed before it', async () => {
  const lines = await run(`import { fail } from 'shapes';\nconsole.log(1);\nfail('no_such_shape');`);
  assert.deepEqual(lines, [
    { kind: 'log', text: '1' },
    { kind: 'error', text: 'RangeError: no_such_shape' },
  ]);
});

test('code that imports an unlisted module, or a name a module lacks, does not run', async () => {
  for (const source of [
    `console.log('ran');\nimport fs from 'node:fs';`,
    `console.log('ran');\nimport { Circle } from 'shapes';`,
    `console.log('ran');\nimport shapes from 'shapes';`,
  ]) {
    const lines = await run(source);
    assert.equal(lines.length, 1, source);
    assert.equal(lines[0]?.kind, 'error', source);
  }
});

test('a cell ending in a declaration has no result', async () => {
  assert.deepEqual(await run(`const n = 1 + 1;`), []);
});

test('a default import binds the default export of a module that has one', async () => {
  const lines = await run(`import sides from './sides.json';\nsides.length;`);
  assert.deepEqual(lines, [{ kind: 'result', text: '3' }]);
});

test('a cell that returns a chart description yields it as a display, after its console output', async () => {
  const outputs = await run(`import { lineChart } from 'notebook';
import sides from './sides.json';
import { Square } from 'shapes';

console.log('drawing');
lineChart({ title: 'Area by side', unit: 'cm²', labels: sides.map(String), series: [{ name: 'square', values: sides.map(side => new Square(side).area()) }] });`);
  assert.deepEqual(outputs, [
    { kind: 'log', text: 'drawing' },
    {
      kind: 'display',
      display: {
        type: 'line-chart',
        title: 'Area by side',
        unit: 'cm²',
        labels: ['1', '2', '3'],
        series: [{ name: 'square', values: [1, 4, 9] }],
      },
    },
  ]);
});

test('a cell that returns a list of descriptions yields one display each, in order', async () => {
  const outputs = await run(`import { barChart, table } from 'notebook';
[
  barChart({ title: 'Sides', unit: 'cm', bars: [{ label: 'a', value: 2, group: 'square' }] }),
  table({ caption: 'Sides', columns: ['shape', 'side'], rows: [['a', '2']] }),
];`);
  assert.deepEqual(
    outputs.map((output) => output.kind === 'display' && output.display.type),
    ['bar-chart', 'table'],
  );
});

test('an object that only looks like a chart description stays a plain result', async () => {
  const outputs = await run(`({ type: 'table', caption: 'Sides', columns: [], rows: [] });`);
  assert.equal(outputs.length, 1);
  assert.equal(outputs[0]?.kind, 'result');
});
