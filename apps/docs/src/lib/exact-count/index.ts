import { env } from 'cloudflare:workers';
import type { TokenizerService } from '@stopdividingbyfour/tokenizer-contract';
import catalog from '../model-catalog.ts?estimators';
import { includesMessageFraming } from '../model-estimates';
import { firstSupported, type ExactCounter } from './counter';
import { openAiCounter } from './openai';
import { tokenServerCounter } from './token-server';

// Apps cannot import each other's types, so the binding is typed by the contract both of them share.
const tokenizerService = env.TOKENIZER as unknown as TokenizerService;

export const exactCounter: ExactCounter = firstSupported(
  openAiCounter(catalog),
  // Families estimated from whole requests, such as Claude, have no public tokenizer to count with.
  tokenServerCounter(tokenizerService, ({ tokenizer }) => !includesMessageFraming(tokenizer)),
);
