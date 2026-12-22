import { z } from 'zod';

export const exactCountResult = z.discriminatedUnion('status', [
  z.object({ status: z.literal('counted'), tokens: z.int().nonnegative() }),
  /** The model has no public tokenizer, so asking again will not help. */
  z.object({ status: z.literal('unsupported') }),
  /** The server is still starting. Ask again. */
  z.object({ status: z.literal('starting') }),
  /** The count exists but could not be obtained this time. */
  z.object({ status: z.literal('failed') }),
]);
export type ExactCountResult = z.infer<typeof exactCountResult>;

/** Only an explicit passthrough request may forward text to a provider. */
export type ExactCountRequest = { text: string } & ({ model: string; passthrough?: 'grok' } | { tokenizer: string });

/** The RPC methods of the `stopdividingbyfour-server` Worker, called through a service binding. */
export interface TokenizerService {
  /** Waits up to `startupWaitMs` for the server to start before it answers `starting`. */
  countExact(request: ExactCountRequest, options: { startupWaitMs: number }): Promise<ExactCountResult>;
}
