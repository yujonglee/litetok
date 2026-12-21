import { readFile } from 'node:fs/promises';
import { satteri } from '@astrojs/markdown-satteri';
import { prepareCodeFence } from '@stopdividingbyfour/notebook-markdown/code-fence';
import { codeFences } from '@stopdividingbyfour/notebook-markdown/code-fences';
import { parseFrontmatter } from 'astro/markdown';
import { createServer } from 'vite';

const suffix = '?fences';

// The kernel needs dynamic JavaScript execution. Run it in Node during compilation
// and bundle only the initial results and highlighted source into the Worker.
export function notebookFences() {
  return {
    name: 'notebook-fences',
    enforce: 'pre',
    async load(id) {
      if (!id.endsWith('.mdx' + suffix)) return;
      const page = id.slice(0, -suffix.length);
      this.addWatchFile(page);
      const blocks = [];
      const collect = {
        name: 'collect-fences',
        mdxJsxFlowElement(node) {
          if (node.name !== 'CodeFence') return;
          blocks.push(Object.fromEntries(node.attributes.map((attr) => [attr.name, attr.value ?? true])));
        },
      };
      const { content, frontmatter } = parseFrontmatter(await readFile(page, 'utf8'));
      const renderer = await satteri({
        features: { math: true },
        mdastPlugins: [codeFences, collect],
      }).createMdxRenderer({ syntaxHighlight: false }, {});
      await renderer.process(content, page, frontmatter);
      const vite = await createServer({
        configFile: false,
        server: { middlewareMode: true, watch: null, hmr: false },
        optimizeDeps: { noDiscovery: true },
      });
      try {
        const { kernel } = await vite.environments.ssr.runner.import('/src/lib/kernel.ts');
        for (const file of vite.environments.ssr.moduleGraph.fileToModulesMap.keys()) {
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
