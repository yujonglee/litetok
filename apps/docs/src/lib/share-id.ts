import { createHash } from 'node:crypto';
import type { TextShareInput } from './shares';

/** Hash a fixed tuple so request key order and the availability of an exact count cannot change the link. */
export function shareId({ text, model, tokenizer, locale }: TextShareInput): string {
  const content = JSON.stringify([text, model, tokenizer, locale]);
  return createHash('sha256').update(content).digest('base64url');
}
