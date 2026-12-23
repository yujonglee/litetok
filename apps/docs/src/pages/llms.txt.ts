import type { APIRoute } from 'astro';
import { frontmatter } from './_notebook.mdx';

export const prerender = true;

export const GET: APIRoute = ({ site }) => {
  const lines = [
    `# ${frontmatter.title}`,
    '',
    `> ${frontmatter.description}`,
    '',
    '## Overview',
    '',
    `- [Notebook](${new URL('/md', site)}): Examples, accuracy and benchmarks`,
  ];

  for (const { title, links } of __DOCS_NAV__) {
    lines.push('', `## ${title}`, '');
    for (const { label, href, markdownHref } of links) {
      lines.push(`- [${label}](${new URL(markdownHref ?? href, site)})`);
    }
  }

  return new Response(lines.join('\n') + '\n', { headers: { 'Content-Type': 'text/plain; charset=utf-8' } });
};
