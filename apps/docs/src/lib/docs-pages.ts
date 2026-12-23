import { languages } from '@stopdividingbyfour/doc-typescript/schema';
import { packageName, repository, rustDocsLive } from '../../project.mjs';
import { languageNames } from './api/reference.ts';

type Link = { label: string; href: string };
export type NavGroup = {
  title: string;
  links: (Link & { markdownHref?: string; external?: boolean; children?: Link[] })[];
};

export const docsNav: NavGroup[] = [
  {
    title: 'Documentation',
    links: [
      { label: 'Getting started', href: '/docs' },
      { label: 'Framing', href: '/docs/framing' },
      { label: 'Modality', href: '/docs/modality' },
      { label: 'Model registry', href: '/docs/registry' },
      { label: 'Training', href: '/docs/training' },
      { label: 'Inference', href: '/docs/inference' },
    ],
  },
  {
    title: 'SDK',
    links: [
      ...languages.map((language) => ({
        label: languageNames[language],
        href: `/docs/${language}`,
        markdownHref: `/docs/${language}.md`,
      })),
      {
        label: 'Rust',
        href: rustDocsLive
          ? `https://docs.rs/${packageName}`
          : `https://github.com/${repository}/tree/main/crates/${packageName}`,
        external: true,
      },
    ],
  },
];

/** Only local pages have HTML files and Worker routes to check. */
export const docsPages = docsNav.flatMap(({ links }) => links.filter((link) => !link.external));
