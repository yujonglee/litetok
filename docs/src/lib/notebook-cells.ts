import fences from '../pages/_notebook.mdx?fences';

export const notebookCells: Record<string, string> = {};
for (const fence of fences.values()) {
  if (fence.kind === 'static') continue;
  const { id, code } = fence.props;
  if (!id || Object.hasOwn(notebookCells, id)) throw new Error('Runnable fences need unique IDs');
  notebookCells[id] = code;
}
