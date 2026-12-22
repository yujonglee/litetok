export interface ReadinessOptions {
  /** Whether the container process is still up. */
  running: () => boolean;
  deadline: AbortSignal;
  wait: () => Promise<unknown>;
}

/** `container.start()` returns before the server listens, so poll until it answers, exits, or runs out of time. */
export async function waitUntilHealthy(
  probe: () => Promise<Response>,
  { running, deadline, wait }: ReadinessOptions,
): Promise<void> {
  let cause: unknown;
  while (!deadline.aborted) {
    if (!running()) throw new Error('container exited before it became healthy', { cause });
    try {
      const response = await probe();
      await response.body?.cancel();
      if (response.ok) return;
      cause = new Error(`health check returned ${response.status}`);
    } catch (error) {
      cause = error;
    }
    await wait();
  }
  throw new Error('container did not become healthy in time', { cause });
}
