import { languages } from '@stopdividingbyfour/doc-typescript/schema';
import { languageNames } from './api/reference.ts';

/** The pages of the docs section. The navigation, the link check and the route tests all use this list. */
export const docsPages = [
  { label: 'Getting started', href: '/docs/' },
  { label: 'Model registry', href: '/docs/registry/' },
  ...languages.map((language) => ({ label: languageNames[language], href: `/docs/${language}/` })),
];
