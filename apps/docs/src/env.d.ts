declare namespace Cloudflare {
  interface Env {
    ASSETS: Fetcher;
  }
}

declare namespace App {
  interface Locals {
    /** The share this request opens. `/notebook/estimator` renders it. */
    share?: import('./lib/shares').Share;
  }
}

declare const __NOTEBOOK_PROJECT__: {
  packageName: string;
  repository: string;
  site: string;
};

declare const __DOCS_NAV__: typeof import('./lib/docs-pages').docsNav;
declare const __SOCIAL_CARD_COLORS__: typeof import('../theme-colors.mjs').socialCardColors;
declare const __BENCHMARK_INPUTS__: ReturnType<typeof import('../plugins/benchmark-inputs').benchmarkInputs>;

declare module '*.mdx?source' {
  const source: string;
  export default source;
}

declare module '*.mdx?fences' {
  import type { prepareCodeFence } from '@stopdividingbyfour/notebook-markdown/code-fence';
  const fences: ReadonlyMap<string, Awaited<ReturnType<typeof prepareCodeFence>>>;
  export default fences;
}

declare module '*.mdx?sections' {
  import type { NotebookSection } from '@stopdividingbyfour/notebook-react/notebook';
  const sections: readonly NotebookSection[];
  export default sections;
}

declare module '*.ts?samples' {
  const samples: readonly import('./lib/corpus-samples').CorpusSample[];
  export default samples;
}

declare module '*.ts?summary' {
  const summary: ReturnType<typeof import('../plugins/corpus').summarizeCorpus> & { digest: string };
  export default summary;
}

declare module '*.ts?estimators' {
  const catalog: import('./lib/model-catalog').EstimatorCatalog;
  export default catalog;
}

declare module '*.ts?api' {
  const api: import('./data/api').ApiDocs;
  export default api;
}

declare module '*.ts?rules' {
  const rules: import('./lib/image-grid').ImageRules;
  export default rules;
}
