import type { Language, ReferenceMember, ReferenceSymbol } from '@stopdividingbyfour/doc-typescript/schema';
import type { Runtime, Syntax } from '@stopdividingbyfour/doc-typescript/examples';
import type { HighlightedHtml } from '@stopdividingbyfour/notebook-core';
import type { Link } from '../lib/api/reference';
import api from './api.ts?api';

type Rendered = { signature: HighlightedHtml; counterpart?: Link };

export type ApiMember = Omit<ReferenceMember, 'signature'> & Rendered;
export type ApiSymbol = Omit<ReferenceSymbol, 'signature' | 'members'> &
  Rendered & {
    members: ApiMember[];
  };
export type ApiExample = {
  javascript: { syntax: Syntax; runtime: Runtime; html: HighlightedHtml }[];
  /** The public API it uses, such as `TextTokenizer.countEstimate`. */
  api: string[];
};
export type ApiDocs = {
  references: Record<Language, ApiSymbol[]>;
  examples: Record<string, ApiExample>;
};

export const { references, examples } = api;

/** The names of the examples that use a symbol or one of its members. */
export const examplesUsing = (symbol: string) =>
  Object.entries(examples)
    .filter(([, { api }]) => api.some((name) => name === symbol || name.startsWith(`${symbol}.`)))
    .map(([name]) => name);
