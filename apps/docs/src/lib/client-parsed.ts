import type { ClientDirective } from 'astro';

declare module 'astro' {
  interface AstroClientDirectives {
    'client:parsed'?: boolean;
  }
}

/** `client:parsed` hydrates once the whole document is parsed, for islands that read elements after them. */
const parsed: ClientDirective = async (load) => {
  const loading = load();
  if (document.readyState === 'loading') {
    await new Promise((resolve) => document.addEventListener('DOMContentLoaded', resolve, { once: true }));
  }
  const hydrate = await loading;
  await hydrate();
};

export default parsed;
