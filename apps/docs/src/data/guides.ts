import type { MDXInstance } from 'astro';
import { type Guide, guideHref } from '../lib/api/guides';

const modules = import.meta.glob<MDXInstance<Guide>>('../guides/*.mdx', { eager: true });

export const guides = Object.entries(modules)
  .map(([path, { default: Content, frontmatter }]) => {
    const slug = path.replace(/^.*\/|\.mdx$/g, '');
    return { slug, href: guideHref(slug), Content, ...frontmatter };
  })
  .toSorted((a, b) => a.order - b.order);
