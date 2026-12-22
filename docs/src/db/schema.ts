import { sql } from 'drizzle-orm';
import { sqliteTable, text } from 'drizzle-orm/sqlite-core';

export const sharesTable = sqliteTable('shares', {
  id: text('id').primaryKey().notNull(),
  text: text('text').notNull(),
  tokenizer: text('tokenizer').notNull(),
  model: text('model'),
  locale: text('locale').notNull(),
  createdAt: text('created_at')
    .notNull()
    .default(sql`(CURRENT_TIMESTAMP)`),
});
