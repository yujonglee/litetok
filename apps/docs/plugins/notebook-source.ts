import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

export const notebookPage = fileURLToPath(new URL('../src/pages/_notebook.mdx', import.meta.url));
const snippets = new URL('../src/snippets/', import.meta.url);

/** Expand whole lines before MDX parsing so the page, runnable fences and downloads see identical text. */
export function expandSnippets(source: string, watch?: (file: string) => void) {
  return source.replace(/^<<<[ \t]+(.*)$/gm, (_, name: string) => {
    const path = name.trim();
    if (!/^[a-z0-9-]+\/[a-z0-9-]+\.(ts|py|rs|md)$/.test(path)) {
      throw new Error(`Invalid snippet path "${path}". Expected group/name.ext under src/snippets.`);
    }
    const file = fileURLToPath(new URL(path, snippets));
    watch?.(file);
    return readFileSync(file, 'utf8').trimEnd();
  });
}

export function readNotebook(watch?: (file: string) => void) {
  watch?.(notebookPage);
  return expandSnippets(readFileSync(notebookPage, 'utf8'), watch);
}
