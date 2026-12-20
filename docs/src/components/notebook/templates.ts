const baseUrl = import.meta.env.BASE_URL.replace(/\/?$/, '/');

export const notebookFiles = [
  { id: 'readme', filename: 'litetok-readme.ipynb', href: `${baseUrl}readme/` },
  { id: 'data', filename: 'litetok-data.ipynb', href: `${baseUrl}data/` },
] as const;

export type NotebookId = (typeof notebookFiles)[number]['id'];

export const datasetFiles = [
  { name: 'bench.json', description: 'Native throughput, cache reuse, and load benchmarks' },
  { name: 'microbench.json', description: 'Criterion API and UTF-8 shape microbenchmarks' },
  { name: 'size.json', description: 'Download and installed package sizes across runtimes' },
].map((file) => ({ ...file, href: baseUrl + file.name }));
