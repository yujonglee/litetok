declare const highlighted: unique symbol;

export type HighlightedHtml = string & { readonly [highlighted]: true };
