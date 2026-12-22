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
  guide: Link;
  javascript: { syntax: Syntax; runtime: Runtime; html: HighlightedHtml }[];
  python: HighlightedHtml;
  rust: HighlightedHtml;
  api: Record<Language, Link[]>;
};
export type ApiDocs = {
  references: Record<Language, ApiSymbol[]>;
  examples: Record<string, ApiExample>;
};

export const { references, examples } = api;

/** The examples that use a symbol or one of its members. */
export const usesOf = (language: Language, symbol: string) =>
  Object.entries(examples).filter(([, { api }]) =>
    api[language].some(({ label }) => label === symbol || label.startsWith(`${symbol}.`)),
  );
