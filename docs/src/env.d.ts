/// <reference types="@cloudflare/workers-types" />

declare namespace Cloudflare {
  interface Env {
    SHARES: D1Database;
    SHARE_WRITES: RateLimit;
  }
}

declare namespace App {
  interface Locals {
    share?: import('./lib/shares').Share;
  }
}

declare const __NOTEBOOK_PROJECT__: {
  packageName: string;
  repository: string;
  site: string;
  pagesUrl: string;
};

declare module '*.mdx?fences' {
  import type { prepareCodeFence } from '@litetok/notebook-markdown/code-fence';
  const fences: ReadonlyMap<string, Awaited<ReturnType<typeof prepareCodeFence>>>;
  export default fences;
}
