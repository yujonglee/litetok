import { DurableObject } from 'cloudflare:workers';
import { drain } from './drain.ts';
import { waitUntilHealthy } from './readiness.ts';

const PORT = 3000;
const IDLE_TIMEOUT_MS = 10 * 60 * 1000;
const DRAIN_TIMEOUT_MS = 30 * 1000;
const PROBE_TIMEOUT_MS = 1000;

export class TokenizerServer extends DurableObject {
  #ready: Promise<void> | undefined;

  override async fetch(request: Request): Promise<Response> {
    const container = this.ctx.container;
    if (!container) throw new Error('TokenizerServer has no container configured');

    if (!container.running) this.#ready = undefined;
    this.#ready ??= this.#start(container);
    try {
      await this.#ready;
    } catch (error) {
      this.#ready = undefined;
      console.error(error);
      return Response.json({ error: 'server is starting' }, { status: 503, headers: { 'Retry-After': '5' } });
    }

    const url = new URL(request.url);
    url.protocol = 'http:';
    url.host = 'container';
    return container.getTcpPort(PORT).fetch(new Request(url, request));
  }

  async #start(container: Container): Promise<void> {
    // Deploys leave the running container on its old image. The image is empty while it is still starting.
    const running = await container.inspect();
    if (running?.image && running.image !== container.images.server) {
      await drain(container, scheduler.wait(DRAIN_TIMEOUT_MS));
    }

    if (!container.running) {
      container.start({
        image: container.images.server!,
        instance: 'basic',
        // Tokenizers missing from the image are downloaded from Hugging Face.
        enableInternet: true,
        // Parsing several large tokenizers at once can exhaust the 1 GiB of a `basic` instance.
        env: { MAX_CONCURRENT_LOADS: '1' },
      });
    }
    await container.setInactivityTimeout(IDLE_TIMEOUT_MS);
    const port = container.getTcpPort(PORT);
    await waitUntilHealthy(
      () => port.fetch('http://container/healthz', { signal: AbortSignal.timeout(PROBE_TIMEOUT_MS) }),
      {
        attempts: 100,
        wait: () => scheduler.wait(200),
      },
    );
  }
}

export default {
  fetch(request, _env, ctx) {
    return ctx.exports.TokenizerServer.getByName('primary').fetch(request);
  },
} satisfies ExportedHandler;
