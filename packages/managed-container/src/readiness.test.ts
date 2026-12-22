import assert from 'node:assert/strict';
import { test } from 'node:test';
import { waitUntilHealthy } from './readiness.ts';

const wait = async () => {};
const running = () => true;
const refused = new Error('not listening');

test('retries refused connections and unhealthy responses', async () => {
  const outcomes = [
    () => Promise.reject(refused),
    () => Promise.resolve(new Response(null, { status: 503 })),
    () => Promise.resolve(new Response('ok')),
  ];
  let probes = 0;
  await waitUntilHealthy(() => outcomes[probes++]!(), { running, deadline: new AbortController().signal, wait });
  assert.equal(probes, 3);
});

test('gives up at the deadline with the last failure as the cause', async () => {
  const deadline = new AbortController();
  let probes = 0;
  await assert.rejects(
    waitUntilHealthy(
      () => {
        if (++probes === 3) deadline.abort();
        return Promise.reject(refused);
      },
      { running, deadline: deadline.signal, wait },
    ),
    { message: 'container did not become healthy in time', cause: refused },
  );
  assert.equal(probes, 3);
});

test('stops probing as soon as the container exits', async () => {
  let probes = 0;
  await assert.rejects(
    waitUntilHealthy(
      () => {
        probes++;
        return Promise.reject(refused);
      },
      { running: () => probes === 0, deadline: new AbortController().signal, wait },
    ),
    { message: 'container exited before it became healthy', cause: refused },
  );
  assert.equal(probes, 1);
});
