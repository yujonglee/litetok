import assert from 'node:assert/strict';
import { test } from 'node:test';
import { drain } from './drain.ts';

function fakeContainer(onSignal: (exit: (error?: Error) => void) => void) {
  let resolve!: () => void;
  let reject!: (error: Error) => void;
  const promise = new Promise<void>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  const calls: string[] = [];
  const container = {
    monitor: () => promise,
    signal(signo: number) {
      calls.push(`signal ${signo}`);
      onSignal((error) => {
        if (error) reject(error);
        else resolve();
      });
    },
    async destroy() {
      calls.push('destroy');
    },
  };
  return { container, calls };
}

const never = new Promise<void>(() => {});

test('lets a container that exits on SIGTERM finish', async () => {
  const { container, calls } = fakeContainer((exit) => exit());
  await drain(container, never);
  assert.deepEqual(calls, ['signal 15']);
});

test('treats a non-zero exit as stopped', async (t) => {
  t.mock.method(console, 'error', () => {});
  const { container, calls } = fakeContainer((exit) => exit(new Error('exit code 1')));
  await drain(container, never);
  assert.deepEqual(calls, ['signal 15']);
});

test('destroys a container that outlives the deadline', async () => {
  const { container, calls } = fakeContainer(() => {});
  await drain(container, Promise.resolve());
  assert.deepEqual(calls, ['signal 15', 'destroy']);
});
