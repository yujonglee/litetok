import { z } from 'zod';

const sha256 = z.string().regex(/^[a-f0-9]{64}$/);
export const Provenance = z.object({
  commit: z.string().regex(/^[a-f0-9]{40}$/),
  dirty: z.boolean(),
  weightCount: z.number().int().positive(),
  weightsSha256: sha256,
  corpusSha256: sha256,
});
export const Versions = z.record(z.string(), z.object({ version: z.string(), source: z.string().optional() }));

interface Snapshot {
  measuredAt: string;
  provenance?: unknown;
  versions?: z.infer<typeof Versions>;
  heldOut?: { corpusSha256?: string };
}

interface Inputs {
  weightCount: number;
  weightsSha256: string;
  corpusSha256: string;
  versions?: z.infer<typeof Versions>;
}

export function snapshotStatus(snapshot: Snapshot, current: Inputs) {
  const provenance = Provenance.safeParse(snapshot.provenance).data;
  const stale =
    !provenance ||
    provenance.weightCount !== current.weightCount ||
    provenance.weightsSha256 !== current.weightsSha256 ||
    provenance.corpusSha256 !== current.corpusSha256 ||
    (current.versions !== undefined && snapshot.heldOut?.corpusSha256 !== current.corpusSha256) ||
    Object.entries(current.versions ?? {}).some(([name, expected]) => {
      const actual = snapshot.versions?.[name];
      return actual?.version !== expected.version || actual?.source !== expected.source;
    });

  const date = snapshot.measuredAt.slice(0, 10);
  if (!provenance) {
    // aa2c085 introduced the 23-feature scanner after both original captures.
    const earlier = date < '2026-12-22' ? ' before the 23-feature estimator' : '';
    return { stale, note: `Measured ${date} UTC${earlier}. The source revision is unverified.` };
  }
  const revision = provenance.commit.slice(0, 12) + (provenance.dirty ? ' with local changes' : '');
  const warning = stale ? ' Benchmark inputs have changed since this run.' : '';
  return { stale, note: `Measured ${date} UTC at ${revision}.${warning}` };
}
