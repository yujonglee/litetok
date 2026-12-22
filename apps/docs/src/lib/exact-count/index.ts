import { env } from 'cloudflare:workers';
import type { TokenizerService } from '@stopdividingbyfour/tokenizer-contract';
import catalog from '../model-catalog.ts?estimators';
import { firstSupported, type ExactCounter } from './counter';
import { openAiCounter } from './openai';
import { tokenServerCounter } from './token-server';

// Apps cannot import each other's types, so the binding is typed by the contract both of them share.
const tokenizerService = env.TOKENIZER as unknown as TokenizerService;

export const exactCounter: ExactCounter = firstSupported(
  openAiCounter(catalog),
  // Hosted raw counts and single-user fits have no public tokenizer to run on the server.
  tokenServerCounter(tokenizerService, ({ tokenizer }) => catalog.estimators[tokenizer]?.kind === 'text'),
);
