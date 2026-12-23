import { env } from 'cloudflare:workers';
import { and, eq, isNull, sql } from 'drizzle-orm';
import { drizzle } from 'drizzle-orm/d1';
import { sharesTable } from '../db/schema';
import { shareHash } from './share-hash';
import { shareId } from './share-links';
import type { ShareStore } from './shares';

const db = () => drizzle(env.SHARES);

export const shares: ShareStore = {
  async create(input) {
    // A retry can fill a previously unavailable count. Return the count actually saved.
    const [share] = await db()
      .insert(sharesTable)
      .values({ ...input, id: crypto.randomUUID(), contentHash: shareHash(input) })
      .onConflictDoUpdate({
        target: sharesTable.contentHash,
        set: { exactTokens: sql`coalesce(${sharesTable.exactTokens}, excluded.exact_tokens)` },
      })
      .returning({ id: sharesTable.id, exactTokens: sharesTable.exactTokens });
    return share!;
  },
  async get(id) {
    const parsed = shareId.safeParse(id);
    if (!parsed.success) return null;
    const row = await db().select().from(sharesTable).where(eq(sharesTable.id, parsed.data)).get();
    return row ?? null;
  },
  async setExactTokens(id, exactTokens, input) {
    await db()
      .update(sharesTable)
      .set({ exactTokens })
      .where(
        and(
          eq(sharesTable.id, id),
          isNull(sharesTable.exactTokens),
          // When the client supplies the ID, bind the result to the exact draft we counted.
          input && eq(sharesTable.contentHash, shareHash(input)),
        ),
      );
  },
};
