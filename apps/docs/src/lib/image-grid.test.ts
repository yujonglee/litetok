import assert from 'node:assert/strict';
import { test } from 'node:test';
import { ImageCounter } from 'stopdividingbyfour/wasm';
import { DETAILS, IMAGE_MODELS, imageGrid } from './image-grid.ts';

const sides = [1, 27, 28, 29, 384, 512, 513, 768, 819, 1000, 1080, 1520, 1920, 2048, 2160, 2577, 3840, 6001, 20_000];

test('the drawn grids add up to the counts the package returns', () => {
  for (const model of IMAGE_MODELS) {
    const counter = ImageCounter.fromModel(model);
    for (const width of sides) {
      for (const height of sides) {
        for (const detail of DETAILS) {
          const grid = imageGrid(model, { width, height }, detail);
          assert.equal(
            grid.tokens,
            counter.count(width, height, detail),
            `${model} ${width}x${height} ${detail}: ${grid.formula}`,
          );
        }
      }
    }
  }
});

test('grids show the provider downscale', () => {
  assert.deepEqual(imageGrid('claude-haiku-4-5', { width: 1920, height: 1080 }, 'auto').size, {
    width: 1456,
    height: 819,
  });
  assert.equal(imageGrid('gpt-5.1', { width: 1920, height: 1080 }, 'high').formula, '70 + 3 × 2 tiles × 140 = 910');
});
