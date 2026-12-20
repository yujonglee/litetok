import assert from 'node:assert/strict';
import { test } from 'node:test';
import { defineCatalog, displayEntry, extendCatalog, isDisplay, type DisplayNode } from './catalog.ts';
import { builtinCatalog } from './display.ts';
import { javascriptKernel } from './javascript.ts';

interface MetricCard extends DisplayNode<'metric-card'> {
  readonly label: string;
  readonly value: number;
}

test('defineCatalog enforces closed type membership and WeakSet provenance', () => {
  const catalog = defineCatalog({
    'metric-card': displayEntry<MetricCard>({ description: 'Single KPI metric card' }),
  });

  assert.deepEqual(catalog.types, ['metric-card']);
  assert.equal(catalog.has('metric-card'), true);
  assert.equal(catalog.has('table'), false);

  const forged = { type: 'metric-card', label: 'MAPE', value: 1.5 };
  assert.equal(isDisplay(forged), false);
  assert.equal(catalog.is(forged), false);

  const declared = catalog.declare({ type: 'metric-card', label: 'MAPE', value: 1.5 });
  assert.equal(isDisplay(declared), true);
  assert.equal(catalog.is(declared), true);
  assert.equal(builtinCatalog.is(declared), false);

  assert.throws(
    () => catalog.declare({ type: 'unknown' as 'metric-card', label: 'x', value: 0 }),
    /not in this catalog/,
  );
});

test('extendCatalog composes built-in and custom displays for javascriptKernel', async () => {
  const customCatalog = extendCatalog(builtinCatalog, {
    'metric-card': displayEntry<MetricCard>({ description: 'Single KPI metric card' }),
  });
  const metric = (label: string, value: number): MetricCard =>
    customCatalog.declare({ type: 'metric-card', label, value });

  const customKernel = javascriptKernel({
    catalog: customCatalog,
    notebook: { metric },
  });

  const outputs = await customKernel(`import { metric, widgets } from 'notebook';
widgets.grid([metric('MAPE', 1.4), metric('Throughput', 900)], { columns: 2 });`);

  assert.deepEqual(outputs, [
    {
      kind: 'display',
      display: {
        type: 'grid',
        columns: 2,
        items: [
          [{ type: 'metric-card', label: 'MAPE', value: 1.4 }],
          [{ type: 'metric-card', label: 'Throughput', value: 900 }],
        ],
      },
    },
  ]);

  // A kernel without the extended catalog treats custom displays as plain results.
  const defaultKernel = javascriptKernel({ notebook: { metric } });
  const fallbackOutputs = await defaultKernel(`import { metric } from 'notebook';
metric('MAPE', 1.4);`);
  assert.equal(fallbackOutputs.length, 1);
  assert.equal(fallbackOutputs[0]?.kind, 'result');
});
