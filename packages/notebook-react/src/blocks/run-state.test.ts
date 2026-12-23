import assert from 'node:assert/strict';
import test from 'node:test';
import { outcomeOf, runButtonState, runStatus } from './run-state.ts';

test('a running button keeps focus: it is aria-disabled and busy, not natively disabled', () => {
  assert.deepEqual(runButtonState(true, true), { disabled: false, 'aria-disabled': true, 'aria-busy': true });
});

test('a button is natively disabled only before the page is ready', () => {
  assert.deepEqual(runButtonState(false, false), { disabled: true, 'aria-disabled': false, 'aria-busy': false });
  assert.deepEqual(runButtonState(true, false), { disabled: false, 'aria-disabled': false, 'aria-busy': false });
});

test('a run fails when an error ends its output, not when it only logs one', () => {
  const log = { kind: 'log', text: 'a' } as const;
  const error = { kind: 'error', text: 'b' } as const;
  assert.equal(outcomeOf([]), 'finished');
  assert.equal(outcomeOf([error, log]), 'finished');
  assert.equal(outcomeOf([log, error]), 'failed');
});

test('the status is empty before and during a run, so repeated outcomes are announced', () => {
  assert.equal(runStatus(false, undefined), '');
  assert.equal(runStatus(true, 'finished'), '');
  assert.equal(runStatus(false, 'finished'), 'Run finished');
  assert.equal(runStatus(false, 'failed'), 'Run failed');
});
