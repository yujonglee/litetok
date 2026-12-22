import { env } from 'cloudflare:workers';
import { includesMessageFraming } from '../model-estimates';
import { firstSupported, type ExactCounter } from './counter';
import { openAiCounter } from './openai';
import { tokenServerCounter } from './token-server';

export const exactCounter: ExactCounter = firstSupported(
  openAiCounter,
  // Families estimated from whole requests, such as Claude, have no public tokenizer to count with.
  tokenServerCounter(env.TOKENIZER, ({ tokenizer }) => !includesMessageFraming(tokenizer)),
);
