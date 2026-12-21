declare module '*.mdx?fences' {
  import type { prepareCodeFence } from '@litetok/notebook-markdown/code-fence';
  const fences: ReadonlyMap<string, Awaited<ReturnType<typeof prepareCodeFence>>>;
  export default fences;
}
