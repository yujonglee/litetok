import assert from 'node:assert/strict';
import { before, mock, test } from 'node:test';
import { scheduler } from 'node:timers/promises';
import { ManagedContainer, type ContainerSpec } from './managed-container.ts';

Object.assign(globalThis, { scheduler });

const spec: ContainerSpec = {
  port: 3000,
  healthPath: '/healthz',
  start: (images) => ({ image: images.server! }),
  timeouts: { idleMs: 1000, drainMs: 20, startupMs: 60, probeMs: 20, probeIntervalMs: 2 },
};

class FakeContainer {
  images = { server: 'new' };
  running = false;
  image = '';
  healthy = true;
  probes = 0;
  events: string[] = [];
  #exit = Promise.withResolvers<void>();

  start({ image }: { image: string }) {
    this.events.push(`start ${image}`);
    this.image = image;
    this.running = true;
    this.#exit = Promise.withResolvers();
    this.#exit.promise.catch(() => {});
  }
  crash() {
    this.running = false;
    this.#exit.reject(new Error('exit code 137'));
  }
  signal() {
    this.events.push('signal');
    this.running = false;
    this.#exit.resolve();
  }
  async destroy() {
    this.events.push('destroy');
    this.running = false;
    this.#exit.resolve();
  }
  monitor = () => this.#exit.promise;
  setInactivityTimeout = async () => {};
  inspect = async () => (this.running ? { image: this.image } : undefined);
  getTcpPort = () => ({
    fetch: async (input: string | Request) => {
      if (!this.running) throw new Error('not listening');
      if (typeof input !== 'string') {
        input.signal.throwIfAborted();
        return new Response(new URL(input.url).pathname);
      }
      this.probes++;
      return new Response(null, { status: this.healthy ? 200 : 503 });
    },
  });
}

function setup() {
  const container = new FakeContainer();
  const background: Promise<unknown>[] = [];
  const ctx = { container, waitUntil: (promise: Promise<unknown>) => background.push(promise) };
  const managed = new ManagedContainer(ctx as unknown as DurableObjectState, spec);
  return { container, managed, background };
}

before(() => {
  for (const method of ['log', 'warn', 'error'] as const) mock.method(console, method, () => {});
});

test('concurrent callers share one startup', async () => {
  const { container, managed } = setup();
  assert.deepEqual(await Promise.all([managed.ready(500), managed.ready(500)]), ['ready', 'ready']);
  assert.deepEqual(container.events, ['start new']);
  const response = await managed.fetch(new Request('http://worker/count'));
  assert.equal(await response?.text(), '/count');
});

test('startup continues after its caller stops waiting', async () => {
  const { container, managed, background } = setup();
  container.healthy = false;
  assert.equal(await managed.ready(5), 'starting');
  container.healthy = true;
  assert.deepEqual(await Promise.all(background), ['ready']);
  assert.deepEqual(container.events, ['start new']);
});

test('a hung container is destroyed and the next call starts another', async () => {
  const { container, managed } = setup();
  container.healthy = false;
  assert.equal(await managed.ready(500), 'failed');
  container.healthy = true;
  assert.equal(await managed.ready(500), 'ready');
  assert.deepEqual(container.events, ['start new', 'destroy', 'start new']);
});

function failedRequest() {
  return new Request('http://worker/count', { signal: AbortSignal.abort(new Error('timed out')) });
}

test('a container that hangs after becoming ready is destroyed and restarted on demand', async () => {
  const { container, managed } = setup();
  assert.equal(await managed.ready(500), 'ready');
  container.healthy = false;
  await assert.rejects(managed.fetch(failedRequest()), /timed out/);
  assert.equal(await managed.ready(500), 'failed');
  assert.deepEqual(container.events, ['start new', 'destroy']);
  container.healthy = true;
  assert.equal(await managed.ready(500), 'ready');
  assert.deepEqual(container.events, ['start new', 'destroy', 'start new']);
});

test('one failed request triggers one successful re-probe without a restart', async () => {
  const { container, managed } = setup();
  assert.equal(await managed.ready(500), 'ready');
  await assert.rejects(managed.fetch(failedRequest()), /timed out/);
  assert.equal(await managed.ready(500), 'ready');
  assert.equal(await managed.ready(500), 'ready');
  assert.equal(container.probes, 2);
  assert.deepEqual(container.events, ['start new']);
});

test('a container that crashed after it was ready is started again', async () => {
  const { container, managed } = setup();
  await managed.ready(500);
  container.crash();
  assert.equal(await managed.fetch(new Request('http://worker/count')), undefined);
  assert.equal(await managed.ready(500), 'ready');
  assert.deepEqual(container.events, ['start new', 'start new']);
});

test('a container left on an old image is drained first', async () => {
  const { container, managed } = setup();
  container.start({ image: 'old' });
  assert.equal(await managed.ready(500), 'ready');
  assert.deepEqual(container.events, ['start old', 'signal', 'start new']);
});
