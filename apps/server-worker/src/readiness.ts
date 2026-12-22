export interface ReadinessOptions {
  attempts: number;
  wait: () => Promise<unknown>;
}

/** `container.start()` returns before the server listens, so poll until it answers. */
export async function waitUntilHealthy(
  probe: () => Promise<Response>,
  { attempts, wait }: ReadinessOptions,
): Promise<void> {
  let cause: unknown;
  for (let attempt = 0; attempt < attempts; attempt++) {
    if (attempt > 0) await wait();
    try {
      const response = await probe();
      await response.body?.cancel();
      if (response.ok) return;
      cause = new Error(`health check returned ${response.status}`);
    } catch (error) {
      cause = error;
    }
  }
  throw new Error('container did not become healthy', { cause });
}
