import assert from 'node:assert/strict';
import test from 'node:test';
import { flightAt, openness, type Dock } from './section-dock.ts';

function dock(length = 64, start = 0): Dock {
  return { start, length, flights: new Map([['intro', { dx: 20, distance: start + length, scale: 1.2 }]]) };
}

test('openness is bounded before and after the dock interval', () => {
  const menu = dock(64, 100);
  assert.equal(openness(menu, 0), 0);
  assert.equal(openness(menu, 132), 0.5);
  assert.equal(openness(menu, 200), 1);
});

test('unmeasured links rest in their menu slots', () => {
  const resting = { dx: 0, y: 0, scale: 1, away: 0 };
  assert.deepEqual(flightAt(null, 'intro', 0), resting);
  assert.deepEqual(flightAt(dock(), 'missing', 0), resting);
});

test('a link finishes moving sideways eight pixels before docking', () => {
  const at = (scroll: number) => flightAt(dock(), 'intro', scroll);
  assert.deepEqual(at(0), { dx: 20, y: 64, scale: 1.2, away: 1 });
  assert.equal(at(28).away, 0.5);
  assert.deepEqual(at(56), { dx: 20, y: 8, scale: 1.2, away: 0 });
  assert.equal(at(64).y, 0);
  assert.equal(at(80).y, 0);
});

test('short and zero-length flights reach the dock without reversing or dividing by zero', () => {
  for (const length of [8, 4, 0]) {
    const menu = dock(length);
    if (length > 0) {
      assert.equal(flightAt(menu, 'intro', 0).away, 1);
      assert.equal(flightAt(menu, 'intro', length / 2).away, 0.5);
    }
    assert.equal(openness(menu, length), 1);
    assert.equal(flightAt(menu, 'intro', length).away, 0);
  }
});
