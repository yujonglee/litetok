import type { ExactCountResult } from '@stopdividingbyfour/tokenizer-contract';
import type { Share } from '../shares.ts';

export type CountInput = Pick<Share, 'text' | 'model' | 'tokenizer'>;

export interface CountLimits {
  /** How long to wait for a stopped server before the result is `starting`. */
  startupWaitMs: number;
  /** How long the whole count may take before the result is `failed`. */
  timeoutMs: number;
}

export interface ExactCounter {
  /** Never rejects: an outage is a `failed` result. */
  count(input: CountInput, limits: CountLimits): Promise<ExactCountResult>;
}

/** A counter for some inputs. `supports` is synchronous so that choosing one never starts a container. */
export interface CounterBackend extends ExactCounter {
  supports(input: CountInput): boolean;
}

/** Uses the first backend that supports the input. */
export function firstSupported(...backends: CounterBackend[]): ExactCounter {
  return {
    async count(input, limits) {
      const backend = backends.find((candidate) => candidate.supports(input));
      return backend ? backend.count(input, limits) : { status: 'unsupported' };
    },
  };
}
