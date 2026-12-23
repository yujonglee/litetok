import type { SavedDraft } from './draft-url.ts';
import type { estimateShare } from './share-estimates.ts';
import { notebookUrl, shareImageUrl } from './share-links.ts';
import type { Share } from './shares.ts';

/** What a request changes in the prerendered notebook. `applyChanges` makes the changes in the HTML. */
export interface PageChanges {
  title?: string;
  description?: string;
  url?: string;
  image?: string;
  /** Let search engines index the page. The prerendered notebook is `noindex`. */
  indexed?: boolean;
  /** The draft the client opens. */
  draft?: SavedDraft;
  /** Trusted HTML to put inside the element each selector matches. */
  html?: Record<string, string>;
}

export const notFoundPage: PageChanges = {
  html: { main: '<h1>Share not found</h1><a href="/">Open notebook</a>' },
};

/** `base` is the public URL of the notebook, without a query. */
export function homePage(base: URL, { hasDraft }: { hasDraft: boolean }): PageChanges {
  return { url: base.href, image: new URL('og.png', base).href, indexed: !hasDraft };
}

export function sharePage(
  base: URL,
  share: Share,
  { chars, tokens, naive }: ReturnType<typeof estimateShare>,
  estimator: string,
): PageChanges {
  const { id, text, model, exactTokens } = share;
  const url = notebookUrl(base, id);
  url.hash = '';
  const format = (count: number) => count.toLocaleString('en-US');
  return {
    title: `~${format(tokens)} tokens (${model}) · stopdividingbyfour`,
    description: `Estimated ${format(tokens)} tokens with ${model} for ${format(chars)} chars (len/4 guesses ${format(naive)}).`,
    url: url.href,
    image: shareImageUrl(base, id).href,
    draft: { text, model, exactTokens },
    html: { '[data-slot="estimator"]': estimator },
  };
}
