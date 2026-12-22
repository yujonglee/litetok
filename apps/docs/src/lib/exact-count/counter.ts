import type { Share } from '../shares.ts';

export type CountInput = Pick<Share, 'text' | 'model' | 'tokenizer'>;

export interface ExactCounter {
  /**
   * Resolves to the exact token count, or `null` when the model has no public tokenizer.
   * Rejects when the count exists but cannot be obtained right now.
   */
  count(input: CountInput, signal?: AbortSignal): Promise<number | null>;
}

/** A counter for some inputs. `supports` is synchronous so that choosing one never starts a container. */
export interface CounterBackend extends ExactCounter {
  supports(input: CountInput): boolean;
}

/** Uses the first backend that supports the input. */
export function firstSupported(...backends: CounterBackend[]): ExactCounter {
  return {
    async count(input, signal) {
      const backend = backends.find((candidate) => candidate.supports(input));
      return backend ? backend.count(input, signal) : null;
    },
  };
}
