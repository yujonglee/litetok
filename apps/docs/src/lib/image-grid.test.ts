import assert from 'node:assert/strict';
import { test } from 'node:test';
import { ImageCounter } from 'stopdividingbyfour/wasm';
import { readImageRules } from '../../plugins/vite/image-rules.ts';
import { DETAILS, gridSum, imageFormula, imageGrid, isDrawable } from './image-grid.ts';
import { resolveModel } from './model-catalog.ts';

const { rules } = await readImageRules();
const sides = [1, 28, 29, 384, 385, 513, 768, 819, 1080, 1520, 1920, 2047, 2048, 2577, 3840, 6001, 20_000];
const screen = { width: 1920, height: 1080 };

test('every model and prefix resolves to the same rule in the notebook and package', () => {
  const models = [...Object.keys(rules.models), ...Object.keys(rules.prefixes).map((prefix) => prefix + 'x')];
  for (const model of models) {
    assert.equal(resolveModel(rules, model), ImageCounter.fromModel(model).name, model);
  }
});

test('prefix lookup accepts the same model ID suffixes as WASM', () => {
  for (const model of ['claude-sonnet-4-5@20250929', 'ft:gpt-4o:組織', 'ft:gpt-4o:' + 'a'.repeat(129)]) {
    assert.equal(resolveModel(rules, model), ImageCounter.fromModel(model).name, model);
  }
  for (const model of ['claude-a b', 'claude-a\u00a0b', 'claude-a\u007fb']) {
    assert.throws(() => ImageCounter.fromModel(model));
    assert.throws(() => imageFormula(rules, model));
  }
});

test('the widget rejects a model with an unsupported image rule', () => {
  assert.throws(() => imageFormula(rules, 'gemini-2.5-flash'), /Cannot draw gemini_tile for gemini-2.5-flash/);
});

test('every drawable registry rule adds up to the package count', () => {
  for (const [spec, formula] of Object.entries(rules.formulas)) {
    if (!isDrawable(formula)) continue;
    const counter = ImageCounter.fromName(spec);
    for (const width of sides) {
      for (const height of sides) {
        for (const detail of DETAILS) {
          const grid = imageGrid(formula, { width, height }, detail);
          const expected = counter.count(width, height, detail);
          assert.equal(grid.tokens, expected, `${spec} ${width}x${height} ${detail}: ${gridSum(grid)}`);
        }
      }
    }
  }
});

test('each drawable formula writes its sum', () => {
  const sums = {
    'gpt-5.1': '70 + 3 × 2 tiles × 140 = 910',
    'gpt-5.4': '60 × 34 patches × 1.2 = 2,448',
    'claude-haiku-4-5': '52 × 30 patches = 1,560',
    'gemini-3.8-flash': '1 × 1 image × 1,120 = 1,120',
  };
  for (const [model, sum] of Object.entries(sums)) {
    assert.equal(gridSum(imageGrid(imageFormula(rules, model), screen, 'high')), sum);
  }
});

test('grids cover the image after the provider downscale', () => {
  const { size } = imageGrid(imageFormula(rules, 'claude-haiku-4-5'), screen, 'auto');
  assert.deepEqual(size, { width: 1456, height: 819 });
});
