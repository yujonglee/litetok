import type { AstroIntegration } from 'astro';

/** Adds the `client:parsed` directive. */
export const clientParsed = (): AstroIntegration => ({
  name: 'client-parsed',
  hooks: {
    'astro:config:setup': ({ addClientDirective }) =>
      addClientDirective({ name: 'parsed', entrypoint: new URL('../../src/lib/client-parsed.ts', import.meta.url) }),
  },
});
