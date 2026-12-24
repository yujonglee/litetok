import { z } from 'zod';

export const countResult = z.discriminatedUnion('status', [
  z.object({ status: z.literal('counted'), tokens: z.int().nonnegative() }),
  z.object({ status: z.literal('estimated'), tokens: z.int().nonnegative() }),
  /** No counter is available for this model. */
  z.object({ status: z.literal('unsupported') }),
  /** The server is still starting. Ask again. */
  z.object({ status: z.literal('starting') }),
  /** The count exists but could not be obtained this time. */
  z.object({ status: z.literal('failed') }),
]);
export type CountResult = z.infer<typeof countResult>;

/** Only an explicit passthrough request may forward text to a provider. */
export interface CountRequest {
  text: string;
  model: string;
  passthrough?: 'grok' | 'cohere';
}

/** The RPC methods of the `stopdividingbyfour-server` Worker, called through a service binding. */
export interface TokenizerService {
  /** Waits up to `startupWaitMs` for the server to start before it answers `starting`. */
  count(request: CountRequest, options: { startupWaitMs: number }): Promise<CountResult>;
}
