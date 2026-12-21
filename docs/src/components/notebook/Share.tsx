import { NotebookShare, type NotebookShareProps } from '@stopdividingbyfour/notebook-react/share';

export function Share({ worker, ...props }: NotebookShareProps & { worker: string }) {
  const createLink = async () => {
    const base = new URL(worker, window.location.href);
    const edits = Object.fromEntries(
      Array.from(document.querySelectorAll<HTMLElement>('[data-cell-edit]'), (cell) => [
        cell.id,
        cell.dataset.cellEdit,
      ]),
    );
    const response = await fetch(new URL('api/shares', base), {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ edits, locale: navigator.language }),
    });
    if (response.status === 413) throw new Error('Keep edits under 64 KB to share this notebook.');
    if (response.status === 429) throw new Error('Too many shares. Try again in a minute.');
    if (!response.ok) throw new Error('Could not save the snapshot. Try again.');
    const { id } = await response.json<{ id: string }>();
    return new URL('s/' + id, base).href;
  };

  return <NotebookShare {...props} createLink={createLink} />;
}
