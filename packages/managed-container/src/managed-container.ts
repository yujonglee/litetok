import { drain } from './drain.ts';
import { waitUntilHealthy } from './readiness.ts';

export interface ContainerSpec {
  port: number;
  healthPath: string;
  start: (images: Container['images']) => ContainerStartupOptions & { image: string };
  timeouts: {
    /** How long the container outlives its last request. */
    idleMs: number;
    /** How long an outdated container may finish its requests. */
    drainMs: number;
    /** How long a container may take to become healthy before it is destroyed. */
    startupMs: number;
    probeMs: number;
    probeIntervalMs: number;
  };
}

type ContainerHost = Pick<DurableObjectState, 'container' | 'waitUntil'>;

export type Readiness = 'ready' | 'starting' | 'failed';

/** Why a stopped container stopped. `monitor()` also settles for a container that stopped before the call. */
async function exitReason(container: Container): Promise<string> {
  const exit = container.monitor().then(
    () => 'exited with code 0',
    (error: unknown) => String(error),
  );
  return Promise.race([exit, scheduler.wait(1000).then(() => 'unknown')]);
}

/** Keeps one healthy container running on the image its spec names. Knows nothing about what the container serves. */
export class ManagedContainer {
  readonly #ctx: ContainerHost;
  readonly #container: Container;
  readonly #spec: ContainerSpec;
  #healthy = false;
  #suspect = false;
  #starting: Promise<Readiness> | undefined;

  constructor(ctx: ContainerHost, spec: ContainerSpec) {
    if (!ctx.container) throw new Error('This Durable Object has no container configured');
    this.#ctx = ctx;
    this.#container = ctx.container;
    this.#spec = spec;
  }

  /** Starts the container if needed. A startup outlives the callers that stop waiting for it. */
  async ready(waitMs: number): Promise<Readiness> {
    if (this.#healthy && !this.#suspect && this.#container.running) return 'ready';
    return Promise.race([this.#startOnce(), scheduler.wait(waitMs).then(() => 'starting' as const)]);
  }

  /** Resolves to `undefined` when the container stops before it responds. */
  async fetch(request: Request): Promise<Response | undefined> {
    const url = new URL(request.url);
    url.protocol = 'http:';
    url.host = 'container';
    try {
      return await this.#container.getTcpPort(this.#spec.port).fetch(new Request(url, request));
    } catch (error) {
      if (this.#container.running) {
        // Re-probe on the next request. This only detects hangs that also affect the health endpoint.
        this.#suspect = true;
        throw error;
      }
      console.error({ message: 'container stopped during a request', error: String(error) });
      return undefined;
    }
  }

  #startOnce(): Promise<Readiness> {
    if (!this.#starting) {
      this.#starting = this.#start().finally(() => {
        this.#starting = undefined;
      });
      this.#ctx.waitUntil(this.#starting);
    }
    return this.#starting;
  }

  async #start(): Promise<Readiness> {
    const container = this.#container;
    const options = this.#spec.start(container.images);
    const startedAt = Date.now();
    const log = () => ({ image: options.image, durationMs: Date.now() - startedAt });
    try {
      if (this.#healthy && !container.running) {
        console.warn({ message: 'container stopped', reason: await exitReason(container) });
      }
      this.#healthy = false;
      await this.#drainOutdated(options.image);
      if (!container.running) container.start(options);
      await container.setInactivityTimeout(this.#spec.timeouts.idleMs);
      await this.#untilHealthy();
      this.#healthy = true;
      this.#suspect = false;
      console.log({ message: 'container ready', ...log() });
      return 'ready';
    } catch (error) {
      const cause = error instanceof Error && error.cause ? String(error.cause) : undefined;
      const reason = container.running ? 'unhealthy' : await exitReason(container);
      console.error({ message: 'container failed to start', ...log(), reason, error: String(error), cause });
      // Otherwise every later request would wait on the same stuck process.
      if (container.running) await container.destroy().catch((failure: unknown) => console.error(failure));
      return 'failed';
    }
  }

  /** Deploys leave the running container on its old image. */
  async #drainOutdated(image: string): Promise<void> {
    const running = await this.#container.inspect();
    // The image is empty while the container is still starting.
    if (!running?.image || running.image === image) return;
    console.log({ message: 'draining outdated container', image: running.image });
    await drain(this.#container, scheduler.wait(this.#spec.timeouts.drainMs));
  }

  #untilHealthy(): Promise<void> {
    const { port, healthPath, timeouts } = this.#spec;
    const target = this.#container.getTcpPort(port);
    return waitUntilHealthy(
      () => target.fetch(`http://container${healthPath}`, { signal: AbortSignal.timeout(timeouts.probeMs) }),
      {
        running: () => this.#container.running,
        deadline: AbortSignal.timeout(timeouts.startupMs),
        wait: () => scheduler.wait(timeouts.probeIntervalMs),
      },
    );
  }
}
