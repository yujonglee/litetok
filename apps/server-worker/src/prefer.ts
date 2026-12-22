/** Reads the seconds in `Prefer: wait=N` (RFC 7240) as milliseconds, capped at `maxMs`, which is also the default. */
export function preferredWaitMs(headers: Headers, maxMs: number): number {
  const seconds = /(?:^|[,;])\s*wait\s*=\s*(\d+)\s*(?:$|[,;])/i.exec(headers.get('Prefer') ?? '')?.[1];
  return seconds === undefined ? maxMs : Math.min(Number(seconds) * 1000, maxMs);
}
