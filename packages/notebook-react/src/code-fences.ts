import { langs } from '@litetok/notebook-core';
import { defineMdastPlugin } from 'satteri';

const supported: ReadonlySet<string> = new Set(langs);

// Turns each fenced code block into `<CodeFence>`, so fences share the notebook's highlighting.
// A fence marked `run` (```ts run) is executed at build time and again live in the browser, and
// one marked `cell` (```ts cell id=speed) is such a fence shown as a numbered code cell of its
// own, which `id` makes linkable.
export const codeFences = defineMdastPlugin({
  name: 'notebook-code-fences',
  code(node, ctx) {
    if (!node.lang || !supported.has(node.lang)) {
      throw new Error(`code fences need one of the languages ${langs.join(', ')}, got ${node.lang ?? 'none'}`);
    }
    const words = node.meta?.split(/\s+/) ?? [];
    const id = words.find((word) => word.startsWith('id='))?.slice('id='.length);
    ctx.replaceNode(node, {
      type: 'mdxJsxFlowElement',
      name: 'CodeFence',
      attributes: [
        { type: 'mdxJsxAttribute', name: 'code', value: node.value },
        { type: 'mdxJsxAttribute', name: 'lang', value: node.lang },
        ...['run', 'cell']
          .filter((flag) => words.includes(flag))
          .map((name) => ({ type: 'mdxJsxAttribute' as const, name, value: null })),
        ...(id ? [{ type: 'mdxJsxAttribute' as const, name: 'id', value: id }] : []),
      ],
      children: [],
    });
  },
});
