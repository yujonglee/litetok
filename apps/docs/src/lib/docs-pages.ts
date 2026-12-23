import { languages } from '@stopdividingbyfour/doc-typescript/schema';
import { languageNames } from './api/reference.ts';

export const guidePages = [
  { label: 'Getting started', href: '/docs/' },
  { label: 'Model registry', href: '/docs/registry/' },
];

export const sdkPages = languages.map((language) => ({ label: languageNames[language], href: `/docs/${language}/` }));

/** Local pages checked by the link checker and route tests. */
export const docsPages = [...guidePages, ...sdkPages];
