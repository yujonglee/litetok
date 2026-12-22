import { readFile } from 'node:fs/promises';
import { satteri } from '@astrojs/markdown-satteri';
import { type CodeFenceProps, prepareCodeFence } from '@stopdividingbyfour/notebook-markdown/code-fence';
import { codeFences } from '@stopdividingbyfour/notebook-markdown/code-fences';
import { parseFrontmatter } from 'astro/markdown';
import { defineMdastPlugin } from 'satteri';
import { createServer, isRunnableDevEnvironment, type Plugin } from 'vite';
import { notebookSections } from '../markdown/notebook-sections.ts';

// The kernel needs dynamic JavaScript execution. Run it in Node during compilation
// and bundle only the initial results and highlighted source into the Worker.
export function notebookFences(): Plugin {
  return {
    name: 'notebook-fences',
    enforce: 'pre',
    async load(id) {
      if (!id.endsWith('.mdx?fences') && !id.endsWith('.mdx?sections')) return;
      const page = id.slice(0, id.lastIndexOf('?'));
      const sectionsOnly = id.endsWith('?sections');
      this.addWatchFile(page);
      const blocks: CodeFenceProps[] = [];
      const collect = defineMdastPlugin({
        name: 'collect-fences',
        mdxJsxFlowElement(node) {
          if (node.name !== 'CodeFence') return;
          // `codeFences` creates these nodes, with only the props of a fence as attributes.
          const attributes = node.attributes.filter((attr) => attr.type === 'mdxJsxAttribute');
          blocks.push(
            Object.fromEntries(attributes.map((attr) => [attr.name, attr.value ?? true])) as unknown as CodeFenceProps,
          );
        },
      });
      const { content, frontmatter } = parseFrontmatter(await readFile(page, 'utf8'));
      const processor = satteri({
        features: { math: true },
        mdastPlugins: sectionsOnly ? [notebookSections] : [codeFences, collect],
      });
      if (!processor.createMdxRenderer) throw new Error('The Markdown processor cannot render MDX.');
      const renderer = await processor.createMdxRenderer({ syntaxHighlight: false }, { optimize: false });
      await renderer.process(content, page, frontmatter);
      // API pages need the notebook links without the notebook kernel or its outputs.
      if (sectionsOnly) return `export default ${JSON.stringify(frontmatter.sections)}`;
      const vite = await createServer({
        configFile: false,
        server: { middlewareMode: true, watch: null, hmr: false },
        optimizeDeps: { noDiscovery: true },
      });
      try {
        const { ssr } = vite.environments;
        if (!isRunnableDevEnvironment(ssr)) throw new Error('The kernel needs a runnable SSR environment.');
        const { kernel } = await ssr.runner.import<typeof import('../../src/lib/kernel.ts')>('/src/lib/kernel.ts');
        for (const file of ssr.moduleGraph.fileToModulesMap.keys()) {
          this.addWatchFile(file);
        }
        const fences = await Promise.all(blocks.map((block) => prepareCodeFence(block, async () => kernel)));
        const entries = blocks.map((block, index) => [JSON.stringify(block, Object.keys(block).sort()), fences[index]]);
        return `export default new Map(${JSON.stringify(entries)})`;
      } finally {
        await vite.close();
      }
    },
  };
}
