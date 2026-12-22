import type { APIRoute } from 'astro';
import type { HighlightedHtml } from '@stopdividingbyfour/notebook-core';
import { examples } from '../../../data/api';
import { defaults, isVisible, variantKey } from '../../../lib/api/choices';

export const prerender = true;

// One switch updates every example. Bundle each alternative together and keep the default in HTML.
export function getStaticPaths() {
  const variants = new Map<string, Record<string, HighlightedHtml>>();
  for (const [name, example] of Object.entries(examples)) {
    for (const panel of example.javascript) {
      if (isVisible(panel, defaults)) continue;
      const key = variantKey(panel);
      const snippets = variants.get(key) ?? {};
      snippets[name] = panel.html;
      variants.set(key, snippets);
    }
  }
  return Array.from(variants, ([variant, snippets]) => ({ params: { variant }, props: { snippets } }));
}

export const GET: APIRoute = ({ props }) => Response.json(props.snippets);
