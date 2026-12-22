export type Guide = {
  title: string;
  /** Position on the page. */
  order: number;
};

export const guideHref = (slug: string) => `/api#${slug}`;
