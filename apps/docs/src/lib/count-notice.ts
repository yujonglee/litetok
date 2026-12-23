import type { CountResult } from '@stopdividingbyfour/tokenizer-contract';

export interface CountNotice {
  text: string;
  busy?: true;
  retry?: true;
}

interface CountQuery {
  data?: CountResult;
  error: Error | null;
  isFetching: boolean;
}

export function countNotice({ data, error, isFetching }: CountQuery, model: string): CountNotice {
  if (error) return isFetching ? COUNTING : { text: error.message, retry: true };
  switch (data?.status) {
    case undefined:
      return COUNTING;
    case 'starting':
      return { text: 'Starting the tokenizer server…', busy: true };
    case 'estimated':
      return { text: `Estimate: ${data.tokens.toLocaleString('en-US')} ${data.tokens === 1 ? 'token' : 'tokens'}` };
    case 'counted':
      return { text: `Exact count: ${data.tokens.toLocaleString('en-US')} ${data.tokens === 1 ? 'token' : 'tokens'}` };
    case 'unsupported':
      return { text: `${model} has no public tokenizer, so this is an estimate.` };
    case 'failed':
      return { text: 'Token count unavailable right now.', retry: true };
  }
}

const COUNTING: CountNotice = { text: 'Counting tokens…', busy: true };
