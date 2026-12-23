import { scrollBehavior } from '@stopdividingbyfour/ui/lib/motion';

export function notebookRoot(from?: Element) {
  const selector = '[data-slot="notebook"]';
  return (from ? from.closest(selector) : document.querySelector(selector)) ?? document;
}

export function notebookCells(from?: Element) {
  return Array.from(notebookRoot(from).querySelectorAll<HTMLElement>('[data-slot="cell"]'));
}

export function focusCell(cell: HTMLElement) {
  cell.focus({ preventScroll: true });
  cell.scrollIntoView({ behavior: scrollBehavior(), block: 'nearest' });
}
