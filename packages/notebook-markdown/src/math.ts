import katex from 'katex';
import { defineHastPlugin, htmlToHast } from 'satteri';

function hasClass(properties: Record<string, unknown> | undefined, name: string): boolean {
  const className = properties?.className;
  return Array.isArray(className) ? className.includes(name) : className === name;
}

function renderMath(tex: string, displayMode: boolean) {
  const html = katex.renderToString(tex.trim(), { displayMode, throwOnError: true });
  const tree = htmlToHast(html, { fragment: true });
  return tree.type === 'root' ? tree.children : [tree];
}

export const math = defineHastPlugin({
  name: 'notebook-katex-math',
  element: [
    {
      filter: ['pre'],
      visit(node, ctx) {
        const code = node.children.find((child) => child.type === 'element' && child.tagName === 'code');
        if (!code || code.type !== 'element' || !hasClass(code.properties, 'math-display')) return;
        ctx.replaceNode(node, renderMath(ctx.textContent(code), true));
      },
    },
    {
      filter: ['code'],
      visit(node, ctx) {
        if (!hasClass(node.properties, 'math-inline')) return;
        ctx.replaceNode(node, renderMath(ctx.textContent(node), false));
      },
    },
  ],
});
