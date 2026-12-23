import type { Output } from '@stopdividingbyfour/notebook-core';

export type RunOutcome = 'finished' | 'failed';

// A thrown error ends the output. An earlier `error` line is only a `console.warn` or `console.error`.
export const outcomeOf = (outputs: readonly Output[]): RunOutcome =>
  outputs.at(-1)?.kind === 'error' ? 'failed' : 'finished';

// Native `disabled` drops focus to the body, so a running button only says that it is disabled.
export const runButtonState = (ready: boolean, running: boolean) => ({
  disabled: !ready,
  'aria-disabled': running,
  'aria-busy': running,
});

// Empty while running, so that a repeated outcome is a change and gets announced again.
export const runStatus = (running: boolean, outcome: RunOutcome | undefined) =>
  running || !outcome ? '' : `Run ${outcome}`;
