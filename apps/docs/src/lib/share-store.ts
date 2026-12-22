import { env } from 'cloudflare:workers';
import { and, eq, isNull } from 'drizzle-orm';
import { drizzle } from 'drizzle-orm/d1';
import { sharesTable } from '../db/schema';
import { shareId } from './share-id';
import type { ShareStore } from './shares';

const db = () => drizzle(env.SHARES);

export const shares: ShareStore = {
  async create(input) {
    const id = shareId(input);
    const inserted = await db()
      .insert(sharesTable)
      .values({ id, ...input })
      .onConflictDoNothing({ target: sharesTable.id })
      .returning({ id: sharesTable.id })
      .get();
    // A previous request may have saved the share while the token server was starting.
    if (!inserted && input.exactTokens !== null) await this.setExactTokens(id, input.exactTokens);
    return { id, created: !!inserted };
  },
  async get(id) {
    if (!/^[A-Za-z0-9_-]{43}$/.test(id)) return null;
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
