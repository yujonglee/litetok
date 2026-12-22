import assert from 'node:assert/strict';
import { test } from 'node:test';
import { waitUntilHealthy } from './readiness.ts';

const wait = async () => {};

test('retries refused connections and unhealthy responses', async () => {
  const outcomes = [
    () => Promise.reject(new Error('not listening')),
    () => Promise.resolve(new Response(null, { status: 503 })),
    () => Promise.resolve(new Response('ok')),
  ];
  let probes = 0;
  await waitUntilHealthy(() => outcomes[probes++]!(), { attempts: 5, wait });
  assert.equal(probes, 3);
});

test('gives up after the attempt limit with the last failure as the cause', async () => {
  const failure = new Error('not listening');
  let probes = 0;
  await assert.rejects(
    waitUntilHealthy(
      () => {
        probes++;
        return Promise.reject(failure);
      },
      { attempts: 3, wait },
    ),
    { message: 'container did not become healthy', cause: failure },
  );
  assert.equal(probes, 3);
});
