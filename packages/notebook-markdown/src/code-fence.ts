import type { Kernel, Lang } from '@stopdividingbyfour/notebook-core';
import { highlight } from './highlight.ts';

export type CodeFenceProps = {
  code: string;
  lang: Lang;
  run?: boolean;
  cell?: boolean;
  collapsed?: boolean;
  id?: string;
};

// Keep highlighting and the initial run on the server. Only the resulting
// props cross the hydration boundary, never the kernel or its loader.
export async function prepareCodeFence(
  { code, lang, run, cell, collapsed, id }: CodeFenceProps,
  loadKernel: () => Promise<Kernel>,
) {
  const html = await highlight(code, lang);
  if (!run && !cell) return { kind: 'static' as const, html };

  const kernel = await loadKernel();
  const output = await kernel(code);
  for (const line of output) {
    if (line.kind === 'error')
      throw new Error(`a runnable code fence failed at build time with ${line.text}:\n${code}`);
  }

  const props = { code, lang, html, output };
  if (cell) return { kind: 'cell' as const, props: { ...props, id, ...(collapsed ? { defaultCollapsed: true } : {}) } };
  return { kind: 'run' as const, props: { ...props, id } };
}
