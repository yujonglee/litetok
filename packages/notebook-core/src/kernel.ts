import type { Display } from './display.ts';

export type Output =
  | { readonly kind: 'log' | 'error' | 'result'; readonly text: string }
  | { readonly kind: 'display'; readonly display: Display };

export type Kernel = (source: string) => Promise<readonly Output[]>;
