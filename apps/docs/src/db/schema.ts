import { sql } from 'drizzle-orm';
import { integer, sqliteTable, text } from 'drizzle-orm/sqlite-core';

export const sharesTable = sqliteTable('shares', {
  id: text('id').primaryKey().notNull(),
  text: text('text').notNull(),
  tokenizer: text('tokenizer').notNull(),
  model: text('model').notNull(),
  exactTokens: integer('exact_tokens'),
  locale: text('locale').notNull(),
  createdAt: text('created_at')
    .notNull()
    .default(sql`(CURRENT_TIMESTAMP)`),
});
