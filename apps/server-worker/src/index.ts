import { ManagedContainer, type ContainerSpec } from '@stopdividingbyfour/managed-container';
import type { ExactCountRequest, ExactCountResult, TokenizerService } from '@stopdividingbyfour/tokenizer-contract';
import { DurableObject, WorkerEntrypoint } from 'cloudflare:workers';
import { env } from './env.ts';
import { countExact } from './exact-count.ts';

const tokenizerServer: ContainerSpec = {
  port: 3000,
  healthPath: '/healthz',
  start: (images) => ({
    image: images.server!,
    instance: 'basic',
    // Tokenizers missing from the image are downloaded from Hugging Face.
    enableInternet: true,
    // Parsing several large tokenizers at once can exhaust the 1 GiB of a `basic` instance.
    env: {
      MAX_CONCURRENT_LOADS: '1',
      OPENAI_API_KEY: env.OPENAI_API_KEY,
      ANTHROPIC_API_KEY: env.ANTHROPIC_API_KEY,
      GEMINI_API_KEY: env.GEMINI_API_KEY,
      MISTRAL_API_KEY: env.MISTRAL_API_KEY,
      GROK_API_KEY: env.GROK_API_KEY,
      HF_TOKEN: env.HF_TOKEN,
    },
  }),
  timeouts: {
    idleMs: 10 * 60_000,
    // Allow for the server's 20 s provider timeout and the 25 s countExact deadline.
    drainMs: 30_000,
    // A new image may still have to be pulled.
    startupMs: 60_000,
    probeMs: 1000,
    probeIntervalMs: 200,
  },
};

const HTTP_STARTUP_WAIT_MS = 25_000;

const unavailable = {
  starting: { error: 'server is starting', retryAfter: '1' },
  failed: { error: 'server failed', retryAfter: '5' },
};

function unavailableResponse(state: keyof typeof unavailable): Response {
  const { error, retryAfter } = unavailable[state];
  return Response.json({ error }, { status: 503, headers: { 'Retry-After': retryAfter } });
}

export class TokenizerServer extends DurableObject implements TokenizerService {
  readonly #server = new ManagedContainer(this.ctx, tokenizerServer);

  override async fetch(request: Request): Promise<Response> {
    const state = await this.#server.ready(HTTP_STARTUP_WAIT_MS);
    if (state !== 'ready') return unavailableResponse(state);
    return (await this.#server.fetch(request)) ?? unavailableResponse('failed');
  }

  async countExact(
    request: ExactCountRequest,
    { startupWaitMs }: { startupWaitMs: number },
  ): Promise<ExactCountResult> {
    if ('passthrough' in request && request.passthrough === 'grok' && !env.GROK_API_KEY) {
      return { status: 'unsupported' };
    }
    const state = await this.#server.ready(startupWaitMs);
    if (state !== 'ready') return { status: state };
    return countExact(this.#server, request);
  }
}

/** Private: other Workers reach the server's HTTP API with `fetch`, or use the typed RPC methods. */
export default class Tokenizer extends WorkerEntrypoint implements TokenizerService {
  get #server() {
    return this.ctx.exports.TokenizerServer.getByName('primary');
  }

  override fetch(request: Request): Promise<Response> {
    return this.#server.fetch(request);
  }

  countExact(request: ExactCountRequest, options: { startupWaitMs: number }): Promise<ExactCountResult> {
    return this.#server.countExact(request, options);
  }
}
