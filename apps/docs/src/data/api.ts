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
  markdown: Record<Language, string>;
  examples: Record<string, ApiExample>;
};

export const { references, markdown, examples } = api;
