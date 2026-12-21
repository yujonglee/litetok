declare namespace Cloudflare {
  interface Env {
    ASSETS: Fetcher;
  }
}

declare namespace App {
  interface Locals {
    readOnly?: boolean;
  }
}

declare const __NOTEBOOK_PROJECT__: {
  packageName: string;
  repository: string;
  site: string;
  pagesUrl: string;
};

declare module '*.tsx?artwork' {
  const artwork: {
    width: number;
    height: number;
    home: string;
    shared: string;
    glyphWidth: number;
    glyphHeight: number;
    glyphs: Record<string, string>;
    colors: number[];
  };
  export default artwork;
}

declare module '*.mdx?fences' {
  import type { prepareCodeFence } from '@stopdividingbyfour/notebook-markdown/code-fence';
  const fences: ReadonlyMap<string, Awaited<ReturnType<typeof prepareCodeFence>>>;
  export default fences;
}
