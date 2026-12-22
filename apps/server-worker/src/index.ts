import { DurableObject } from 'cloudflare:workers';
import { ManagedContainer, type ContainerSpec, type Readiness } from './managed-container.ts';
import { preferredWaitMs } from './prefer.ts';

const tokenizerServer: ContainerSpec = {
  port: 3000,
  healthPath: '/healthz',
  start: (images) => ({
    image: images.server!,
    instance: 'basic',
    // Tokenizers missing from the image are downloaded from Hugging Face.
    enableInternet: true,
    // Parsing several large tokenizers at once can exhaust the 1 GiB of a `basic` instance.
    env: { MAX_CONCURRENT_LOADS: '1' },
  }),
  timeouts: {
    idleMs: 10 * 60_000,
    drainMs: 30_000,
    // A new image may still have to be pulled.
    startupMs: 60_000,
    probeMs: 1000,
    probeIntervalMs: 200,
  },
};

const MAX_WAIT_MS = 25_000;

const unavailable = {
  starting: { code: 'server_starting', error: 'server is starting', retryAfter: 1 },
  failed: { code: 'server_failed', error: 'server failed', retryAfter: 5 },
} satisfies Record<Exclude<Readiness, 'ready'>, object>;

function unavailableResponse(state: keyof typeof unavailable): Response {
  const { retryAfter, ...body } = unavailable[state];
  return Response.json(body, { status: 503, headers: { 'Retry-After': String(retryAfter) } });
}

export class TokenizerServer extends DurableObject {
  readonly #server = new ManagedContainer(this.ctx, tokenizerServer);

  override async fetch(request: Request): Promise<Response> {
    const state = await this.#server.ready(preferredWaitMs(request.headers, MAX_WAIT_MS));
    if (state !== 'ready') return unavailableResponse(state);
    return (await this.#server.fetch(request)) ?? unavailableResponse('failed');
  }
}

export default {
  fetch(request, _env, ctx) {
    return ctx.exports.TokenizerServer.getByName('primary').fetch(request);
  },
} satisfies ExportedHandler;
