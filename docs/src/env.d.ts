declare namespace Cloudflare {
  interface Env {
    ASSETS: Fetcher;
  }
}

declare const __NOTEBOOK_PROJECT__: {
  packageName: string;
  repository: string;
  site: string;
};

declare module '*.tsx?artwork' {
  const artwork: {
    width: number;
    height: number;
    home: string;
    shared: string;
    heroGlyphWidth: number;
    heroGlyphHeight: number;
    heroGlyphs: Record<string, string>;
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

declare module '*.ts?samples' {
  const samples: readonly import('./lib/corpus-samples').CorpusSample[];
  export default samples;
}

declare module '*.ts?estimators' {
  const catalog: import('./lib/model-catalog').EstimatorCatalog;
  export default catalog;
}
