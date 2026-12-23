import { TextTokenizer, tokenizers } from 'stopdividingbyfour/wasm';
import { messageTokens } from './estimate-with.ts';
import { estimateTokens, MEASURED_MODELS, tokenizerForModel } from './model-estimates';
import { naiveTokens } from './naive';
import type { Share } from './shares';

export interface TokenizerEstimate {
  name: string;
  family: string;
  tokens: number;
  charsPerToken: number;
}

export interface PrimaryEstimate {
  name: string;
  tokenizer: string;
  tokens: number;
  charsPerToken: number;
}

export interface ModelRequestEstimate {
  model: string;
  tokens: number;
}

export interface ShareEstimateSummary {
  bytes: number;
  chars: number;
  lines: number;
  naiveDiv4: number;
  primary: PrimaryEstimate;
  tokenizers: TokenizerEstimate[];
  models: ModelRequestEstimate[];
}

export function estimateShare(share: Pick<Share, 'text' | 'model' | 'tokenizer'>): ShareEstimateSummary {
  const bytes = new TextEncoder().encode(share.text).byteLength;
  const chars = Array.from(share.text).length;
  const lines = share.text.length === 0 ? 0 : share.text.split('\n').length;
  const naiveDiv4 = naiveTokens(chars);

  const allTokenizers: TokenizerEstimate[] = tokenizers().map((name) => {
    const tok = new TextTokenizer(name);
    const tokens = tok.countEstimate(share.text);
    return {
      name,
      family: tok.family,
      tokens,
      charsPerToken: tokens > 0 ? chars / tokens : 0,
    };
  });

  const tokenizer = tokenizerForModel(share.model) ?? share.tokenizer;
  const tokens = estimateTokens(share.model, tokenizer, share.text);
  const primary: PrimaryEstimate = {
    name: share.model,
    tokenizer,
    tokens,
    charsPerToken: tokens > 0 ? chars / tokens : 0,
  };

  const models: ModelRequestEstimate[] = MEASURED_MODELS.map((model) => ({
    model,
    tokens: messageTokens(model, share.text),
  }));

  return {
    bytes,
    chars,
    lines,
    naiveDiv4,
    primary,
    tokenizers: allTokenizers,
    models,
  };
}
