import { env } from 'cloudflare:workers';
import { and, eq, isNull, sql } from 'drizzle-orm';
import { drizzle } from 'drizzle-orm/d1';
import { sharesTable } from '../db/schema';
import { shareHash } from './share-hash';
import type { ShareStore } from './shares';

const db = () => drizzle(env.SHARES);

export const shares: ShareStore = {
  async create(input) {
    // Only the random ID leaves the Worker. A retry can fill a previously unavailable count.
    const [share] = await db()
      .insert(sharesTable)
      .values({ ...input, id: crypto.randomUUID(), contentHash: shareHash(input) })
      .onConflictDoUpdate({
        target: sharesTable.contentHash,
        set: { exactTokens: sql`coalesce(${sharesTable.exactTokens}, excluded.exact_tokens)` },
      })
      .returning({ id: sharesTable.id });
    return share!.id;
  },
  async get(id) {
    if (!/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(id)) return null;
    const row = await db().select().from(sharesTable).where(eq(sharesTable.id, id)).get();
    return row ?? null;
  },
  async setExactTokens(id, exactTokens) {
    await db()
      .update(sharesTable)
      .set({ exactTokens })
      .where(and(eq(sharesTable.id, id), isNull(sharesTable.exactTokens)));
  },
};
