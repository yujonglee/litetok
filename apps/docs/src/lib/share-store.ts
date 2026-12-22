import { env } from 'cloudflare:workers';
import { eq } from 'drizzle-orm';
import { drizzle } from 'drizzle-orm/d1';
import { sharesTable } from '../db/schema';
import type { ShareStore } from './shares';

const db = () => drizzle(env.SHARES);

export const shares: ShareStore = {
  async create({ text, model, tokenizer, exactTokens, locale }) {
    const id = crypto.randomUUID();
    await db().insert(sharesTable).values({ id, text, model, tokenizer, exactTokens, locale });
    return id;
  },
  async get(id) {
    if (!/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(id)) return null;
    const row = await db().select().from(sharesTable).where(eq(sharesTable.id, id)).get();
    return row ?? null;
  },
  async setExactTokens(id, exactTokens) {
    await db().update(sharesTable).set({ exactTokens }).where(eq(sharesTable.id, id));
  },
};
