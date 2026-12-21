import { env } from 'cloudflare:workers';
import type { ShareStore } from './shares';

export const shares: ShareStore = {
  async create({ text, tokenizer, locale }) {
    const id = crypto.randomUUID();
    await env.SHARES.prepare('INSERT INTO shares (id, text, tokenizer, locale) VALUES (?, ?, ?, ?)')
      .bind(id, text, tokenizer, locale)
      .run();
    return id;
  },
  async get(id) {
    if (!/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(id)) return null;
    const row = await env.SHARES.prepare('SELECT text, tokenizer, locale, created_at FROM shares WHERE id = ?')
      .bind(id)
      .first<{ text: string; tokenizer: string; locale: string; created_at: string }>();
    if (!row) return null;
    return { id, text: row.text, tokenizer: row.tokenizer, locale: row.locale, createdAt: row.created_at };
  },
};
