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
const run = javascriptKernel({ modules: { shapes, 'shapes/all': shapes, './sides.json': sides } });

test('extra configuration fields do not turn kernel options into importable modules', async () => {
  const config = { modules: { shapes }, metadata: { name: 'demo' } };
  const kernel = javascriptKernel(config);
  assert.deepEqual(await kernel(`import { names } from 'shapes'; names();`), [{ kind: 'result', text: '["square"]' }]);
  assert.equal((await kernel(`import { name } from 'metadata'; name;`))[0]?.kind, 'error');
});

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

test('declarative table supports data, columns, fmt, sortBy, null fallback, and context tones', async () => {
  const outputs = await run(`import { fmt, table } from 'notebook';

const data = [
  { name: 'beta', ms: 2.5, rate: null, ratio: 0.1234 },
  { name: 'alpha', ms: 1.2, rate: 420.5, ratio: 0.0456 },
];

table({
  caption: 'Declarative metrics',
  data,
  sortBy: 'ms',
  columns: [
    { label: 'engine', value: 'name', tone: (row, { min }) => row.ms === min('ms') && 'primary' },
    { label: 'latency', value: 'ms', format: fmt.unit('ms', 2) },
    { label: 'throughput', value: 'rate', format: fmt.number(0) },
    { label: 'error', value: 'ratio', format: fmt.percent(1), tone: 'subtle' },
  ],
});`);
  assert.deepEqual(outputs, [
    {
      kind: 'display',
      display: {
        type: 'table',
        caption: 'Declarative metrics',
        columns: ['engine', 'latency', 'throughput', 'error'],
        rows: [
          [{ text: 'alpha', tone: 'primary' }, '1.2 ms', '421', { text: '4.6%', tone: 'subtle' }],
          ['beta', '2.5 ms', '—', { text: '12.3%', tone: 'subtle' }],
        ],
      },
    },
  ]);
});

test('matrix table coerces numbers and nullish cells', async () => {
  const outputs = await run(`import { table } from 'notebook';

table({
  caption: 'Counts',
  columns: ['item', 'count', 'note'],
  rows: [['a', 42, null]],
});`);
  assert.deepEqual(outputs, [
    {
      kind: 'display',
      display: {
        type: 'table',
        caption: 'Counts',
        columns: ['item', 'count', 'note'],
        rows: [['a', '42', '—']],
      },
    },
  ]);
});

test('declarative barChart and lineChart labelFormat normalize to standard displays', async () => {
  const outputs = await run(`import { barChart, fmt, lineChart } from 'notebook';

[
  barChart({
    title: 'Sizes',
    unit: 'KiB',
    scale: 'log',
    data: [
      { label: 'big', bytes: 4096, mine: false },
      { label: 'small', bytes: 1024, mine: true },
    ],
    label: 'label',
    value: item => item.bytes / 1024,
    group: item => (item.mine ? 'mine' : 'other'),
    sort: 'asc',
  }),
  lineChart({
    title: 'By size',
    unit: 'ms',
    scale: 'log',
    labels: [512, 2048],
    labelFormat: fmt.byteLimit,
    series: [{ name: 'a', values: [1, 2] }],
  }),
];`);
  assert.deepEqual(outputs, [
    {
      kind: 'display',
      display: {
        type: 'bar-chart',
        title: 'Sizes',
        unit: 'KiB',
        scale: 'log',
        bars: [
          { label: 'small', value: 1, group: 'mine' },
          { label: 'big', value: 4, group: 'other' },
        ],
      },
    },
    {
      kind: 'display',
      display: {
        type: 'line-chart',
        title: 'By size',
        unit: 'ms',
        scale: 'log',
        labels: ['512 B', '2 KiB'],
        series: [{ name: 'a', values: [1, 2] }],
      },
    },
  ]);
});

test('declarative table min/max ignore null and undefined measurements', async () => {
  const outputs = await run(`import { table } from 'notebook';

const data = [
  { name: 'missing-null', val: null },
  { name: 'missing-undef', val: undefined },
  { name: 'low', val: 10 },
  { name: 'high', val: 50 },
];

table({
  caption: 'Sparse extrema',
  data,
  columns: [
    {
      label: 'name',
      value: 'name',
      tone: (row, { min, max }) => (row.val === min('val') ? 'primary' : row.val === max('val') ? 'subtle' : false),
    },
    'val',
  ],
});`);
  assert.deepEqual(outputs, [
    {
      kind: 'display',
      display: {
        type: 'table',
        caption: 'Sparse extrema',
        columns: ['name', 'val'],
        rows: [
          ['missing-null', '—'],
          ['missing-undef', '—'],
          [{ text: 'low', tone: 'primary' }, '10'],
          [{ text: 'high', tone: 'subtle' }, '50'],
        ],
      },
    },
  ]);
});

test('display() emits multiple outputs in order and output.clear() resets earlier outputs', async () => {
  const outputs = await run(`import { display, output, table } from 'notebook';

console.log('stale');
display('also stale');
output.clear();
console.log('kept');
display(
  table({ caption: 'First', columns: ['a'], rows: [[1]] }),
  'between',
);
table({ caption: 'Second', columns: ['b'], rows: [[2]] });`);
  assert.deepEqual(outputs, [
    { kind: 'log', text: 'kept' },
    { kind: 'display', display: { type: 'table', caption: 'First', columns: ['a'], rows: [['1']] } },
    { kind: 'result', text: '"between"' },
    { kind: 'display', display: { type: 'table', caption: 'Second', columns: ['b'], rows: [['2']] } },
  ]);
});

test('dataTable sets interactive options and optional index column', async () => {
  const outputs = await run(`import { dataTable } from 'notebook';

dataTable({
  caption: 'Interactive',
  data: [{ name: 'a' }, { name: 'b' }],
  columns: ['name'],
  includeIndex: true,
  rowsPerPage: 10,
});`);
  assert.deepEqual(outputs, [
    {
      kind: 'display',
      display: {
        type: 'table',
        caption: 'Interactive',
        columns: ['#', 'name'],
        rows: [
          [{ text: '0', tone: 'subtle' }, 'a'],
          [{ text: '1', tone: 'subtle' }, 'b'],
        ],
        interactive: { filterable: true, sortable: true, rowsPerPage: 10 },
      },
    },
  ]);
});

test('widgets.tabs and widgets.grid compose displays declaratively', async () => {
  const outputs = await run(`import { table, widgets } from 'notebook';

const t1 = table({ caption: 'One', columns: ['x'], rows: [[1]] });
const t2 = table({ caption: 'Two', columns: ['y'], rows: [[2]] });

widgets.tabs({
  First: t1,
  Second: widgets.grid([t1, t2], { columns: 2 }),
});`);
  assert.deepEqual(outputs, [
    {
      kind: 'display',
      display: {
        type: 'tabs',
        tabs: [
          {
            label: 'First',
            items: [{ type: 'table', caption: 'One', columns: ['x'], rows: [['1']] }],
          },
          {
            label: 'Second',
            items: [
              {
                type: 'grid',
                columns: 2,
                items: [
                  [{ type: 'table', caption: 'One', columns: ['x'], rows: [['1']] }],
                  [{ type: 'table', caption: 'Two', columns: ['y'], rows: [['2']] }],
                ],
              },
            ],
          },
        ],
      },
    },
  ]);
});

test('javascriptKernel options allow extending notebook exports without dropping built-ins', async () => {
  const custom = javascriptKernel({
    modules: { shapes },
    notebook: { double: (n: number) => n * 2 },
  });
  const outputs = await custom(`import { double, fmt } from 'notebook';
import { Square } from 'shapes';
fmt.unit('cm²', 0)(double(new Square(3).area()));`);
  assert.deepEqual(outputs, [{ kind: 'result', text: '"18 cm²"' }]);
});
