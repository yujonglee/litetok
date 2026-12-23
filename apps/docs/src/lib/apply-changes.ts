import type { PageChanges } from './notebook-pages';

const META = {
  title: 'meta[property="og:title"], meta[name="twitter:title"]',
  description:
    'meta[name="description"], meta[property="og:description"], meta[name="twitter:description"], meta[property="og:image:alt"], meta[name="twitter:image:alt"]',
  url: 'meta[property="og:url"]',
  image: 'meta[property="og:image"], meta[property="og:image:url"], meta[name="twitter:image"]',
} as const;

type Tag = Parameters<NonNullable<HTMLRewriterElementContentHandlers['element']>>[0];

/** Stream `template` with `changes` made. Reading the result fails if a change matches no element. */
export function applyChanges(template: Response, changes: PageChanges) {
  const { title, url, indexed, draft, html = {} } = changes;
  const rewriter = new HTMLRewriter();
  const unmatched = new Set<string>();
  const edit = (selector: string, change: (tag: Tag) => void) => {
    unmatched.add(selector);
    rewriter.on(selector, {
      element(tag) {
        unmatched.delete(selector);
        change(tag);
      },
    });
  };

  for (const name of ['title', 'description', 'url', 'image'] as const) {
    const value = changes[name];
    if (value !== undefined) edit(META[name], (tag) => tag.setAttribute('content', value));
  }
  if (title !== undefined) edit('title', (tag) => tag.setInnerContent(title));
  if (url !== undefined) edit('link[rel="canonical"]', (tag) => tag.setAttribute('href', url));
  if (indexed) edit('meta[name="robots"]', (tag) => tag.remove());
  if (draft) {
    // The draft is data. Escape every possible closing script tag in user text.
    const json = JSON.stringify(draft).replaceAll('<', '\\u003c');
    edit('head', (tag) =>
      tag.append(`<script type="application/json" id="shared-draft">${json}</script>`, { html: true }),
    );
  }
  for (const [selector, content] of Object.entries(html)) {
    edit(selector, (tag) => tag.setInnerContent(content, { html: true }));
  }

  rewriter.onDocument({
    end() {
      if (unmatched.size) throw new Error(`Notebook template has no ${[...unmatched].join(' or ')}`);
    },
  });
  return rewriter.transform(template);
}
