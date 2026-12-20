import type { KernelModuleInfo } from '@litetok/notebook-react/panels';

export const notebooks = { readme: 'README', data: 'Data' } as const;
export type NotebookId = keyof typeof notebooks;

const baseUrl = import.meta.env.BASE_URL.replace(/\/?$/, '/');

export const notebookFiles = [
  { id: 'readme', label: notebooks.readme, filename: 'litetok-readme.ipynb', href: `${baseUrl}readme/` },
  { id: 'data', label: notebooks.data, filename: 'litetok-data.ipynb', href: `${baseUrl}data/` },
] as const satisfies readonly {
  readonly id: NotebookId;
  readonly label: string;
  readonly filename: string;
  readonly href: string;
}[];

export type CodeTemplate = {
  readonly id: string;
  readonly label: string;
  readonly description: string;
  readonly code: string;
};

export const codeTemplates: readonly CodeTemplate[] = [
  {
    id: 'estimate',
    label: 'Token estimate',
    description: 'Estimate token counts for any UTF-8 text',
    code: `import { Tokenizer } from 'litetok';\n\nconst tokenizer = new Tokenizer('o200k_base');\ntokenizer.countEstimate('Hello, world!');`,
  },
  {
    id: 'prefix',
    label: 'Prefix checkpoint',
    description: 'Append turns incrementally with Tokenizer.prefix()',
    code: `import { Tokenizer } from 'litetok';\n\nconst prefix = new Tokenizer('o200k_base').prefix();\nprefix.append('System: You are a concise assistant.\\n');\nprefix.append('User: Summarize litetok in one sentence.');\nprefix.estimate();`,
  },
  {
    id: 'endpoints',
    label: 'Mocked provider fetch',
    description: 'Call local Anthropic & OpenAI count endpoints',
    code: `import { postJson } from 'notebook';\nimport { requestModels } from 'litetok';\n\nconst [model] = requestModels();\nawait postJson('https://api.anthropic.com/v1/messages/count_tokens', {\n  model,\n  messages: [{ role: 'user', content: 'Hello from litetok!' }],\n});`,
  },
  {
    id: 'bench',
    label: 'Benchmark table query',
    description: 'Filter or re-sort held-out benchmark passages',
    code: `import { dataTable, fmt } from 'notebook';\nimport { passages } from './data/bench';\n\ndataTable({\n  caption: 'Sorted by replay ms/MB',\n  data: passages,\n  sortBy: 'replayMsPerMB',\n  columns: [\n    { label: 'counter', value: 'label' },\n    { label: 'first pass ms/MB', value: 'firstPassMsPerMB', format: fmt.fixed(2) },\n    { label: 'replay ms/MB', value: 'replayMsPerMB', format: fmt.fixed(2) },\n  ],\n});`,
  },
  {
    id: 'blank',
    label: 'Blank code cell',
    description: 'Start with an empty TypeScript/JavaScript cell',
    code: `import { Tokenizer } from 'litetok';\n\n`,
  },
];

export type CodeSnippet = {
  readonly id: string;
  readonly title: string;
  readonly lang: 'ts' | 'python' | 'rust';
  readonly runnable: boolean;
  readonly code: string;
};

export const codeSnippets: readonly CodeSnippet[] = [
  {
    id: 'js-estimate',
    title: 'Estimate text (JS/TS)',
    lang: 'ts',
    runnable: true,
    code: `import { Tokenizer } from 'litetok';\n\nconst tokenizer = new Tokenizer('o200k_base');\ntokenizer.countEstimate('Hello, world!');`,
  },
  {
    id: 'js-all-tokenizers',
    title: 'Compare all tokenizers (JS/TS)',
    lang: 'ts',
    runnable: true,
    code: `import { table } from 'notebook';\nimport { Tokenizer, tokenizers } from 'litetok';\n\nconst text = 'One scan, 26 features, 104 bytes per tokenizer.';\ntable({\n  caption: 'Estimated tokens across compiled-in tokenizers',\n  data: tokenizers().map(name => new Tokenizer(name)),\n  columns: [\n    { label: 'tokenizer', value: 'name' },\n    'family',\n    { label: 'estimate', value: t => t.countEstimate(text) },\n  ],\n});`,
  },
  {
    id: 'js-prefix',
    title: 'Incremental prefix checkpoint (JS/TS)',
    lang: 'ts',
    runnable: true,
    code: `import { Tokenizer } from 'litetok';\n\nconst prefix = new Tokenizer('cl100k_base').prefix();\nprefix.append('User: Hello\\n');\nconst fork = prefix.fork();\nfork.append('Assistant: Hi there!');\n({ base: prefix.estimate(), branched: fork.estimate() });`,
  },
  {
    id: 'py-estimate',
    title: 'Estimate text (Python)',
    lang: 'python',
    runnable: false,
    code: `import litetok\n\ntokenizer = litetok.Tokenizer("o200k_base")\ntokenizer.count_estimate("Hello, world!")`,
  },
  {
    id: 'rs-estimate',
    title: 'Estimate text (Rust)',
    lang: 'rust',
    runnable: false,
    code: `use litetok::Tokenizer;\n\nlet tokenizer = Tokenizer::from_name("o200k_base")?;\nlet n = tokenizer.count_estimate("Hello, world!");`,
  },
];

export const kernelModules: readonly KernelModuleInfo[] = [
  { name: 'litetok', exports: ['Tokenizer', 'PrefixEstimate', 'estimateSingleUser', 'requestModels', 'tokenizers'] },
  {
    name: 'notebook',
    exports: [
      'display',
      'output',
      'table',
      'dataTable',
      'lineChart',
      'barChart',
      'widgets',
      'fmt',
      'fetch',
      'postJson',
    ],
  },
  {
    name: './data/bench',
    exports: ['bench', 'passages', 'firstPassCpu', 'reuseThroughput', 'growingTime', 'loadRows'],
  },
  { name: './data/microbench', exports: ['microbench', 'highlights', 'sections', 'shapeThroughput'] },
  { name: './data/models', exports: ['modelSizes', 'totalModelBytes'] },
  { name: './data/reports', exports: ['tokenizerReports', 'requestReports'] },
  { name: './data/size', exports: ['packageSize', 'packages'] },
];

export const datasetFiles = [
  { name: 'bench.json', description: 'Native throughput, cache reuse, and load benchmarks' },
  { name: 'microbench.json', description: 'Criterion API and UTF-8 shape microbenchmarks' },
  { name: 'size.json', description: 'Download and installed package sizes across runtimes' },
].map((file) => ({ ...file, href: import.meta.env.BASE_URL.replace(/\/?$/, '/') + file.name }));

export const mockEndpoints = [
  {
    method: 'POST',
    url: 'https://api.anthropic.com/v1/messages/count_tokens',
    body: '{ model, messages: [{ role: "user", content: text }] }',
    backedBy: 'estimateSingleUser(model, text)',
  },
  {
    method: 'POST',
    url: 'https://api.openai.com/v1/responses/input_tokens',
    body: '{ model, input: text }',
    backedBy: "new Tokenizer('o200k_base').countEstimate(text)",
  },
] as const;

const readmeCellLinks = [
  { id: 'speed-table', label: 'Held-out passages (ms/MB)', kind: 'Table' },
  { id: 'first-pass-chart', label: 'First-pass CPU by prompt size', kind: 'Chart' },
  { id: 'reuse-chart', label: 'Throughput by prompt reuse', kind: 'Chart' },
  { id: 'request-local-table', label: 'Request-local cache wall time', kind: 'Table' },
  { id: 'growing-chart', label: 'Growing conversation latency', kind: 'Chart' },
  { id: 'load-table', label: 'Scheduled load p99 latency', kind: 'Table' },
  { id: 'microbench-chart', label: 'API & UTF-8 shape microbenchmarks', kind: 'Chart + Table' },
  { id: 'accuracy-table', label: 'Held-out MAPE vs chars ÷ 4', kind: 'Table' },
  { id: 'provider-endpoints-table', label: 'Mocked provider count endpoints', kind: 'Table' },
  { id: 'model-size-table', label: 'Model weight size by tokenizer', kind: 'Table' },
  { id: 'package-size-chart', label: 'Package & WASM artifact sizes', kind: 'Chart + Table' },
] as const;

export const dataCellLinks = {
  readme: readmeCellLinks,
  data: [{ id: 'rounds-table', label: 'Held-out passages by round', kind: 'Table' }],
} as const;

export const readmeSections = [
  { id: 'top', label: 'Install & Quickstart' },
  { id: 'how', label: 'How the estimate works' },
  { id: 'speed', label: 'Counting held-out passages' },
  { id: 'first-pass', label: 'CPU cost on a first pass' },
  { id: 'reuse', label: 'What changes with repetition?' },
  { id: 'request-local', label: 'Full prompts with request-local caches' },
  { id: 'growing', label: 'Counting a growing conversation' },
  { id: 'load', label: 'What does counting add to a request?' },
  { id: 'microbench', label: 'API and workload microbenchmarks' },
  { id: 'accuracy', label: 'How close is the estimate?' },
  { id: 'provider-endpoints', label: 'Counting through a provider endpoint' },
  { id: 'size', label: 'Model size' },
  { id: 'package-size', label: 'Package and artifact size' },
  { id: 'notes', label: 'Measurement notes' },
] as const;
