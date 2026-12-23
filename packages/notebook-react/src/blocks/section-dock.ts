import { clamp } from 'motion/react';

/** Scroll distance over which the menu row opens, ending as the first link docks. */
const DOCK_DISTANCE = 64;
/** Links finish moving sideways this far below the menu, then rise straight into place. */
const SETTLE_DISTANCE = 8;

type Flight = { dx: number; distance: number; scale: number };
export type Dock = {
  /** Scroll position where the menu row starts to open. */
  start: number;
  length: number;
  /** Per section: offsets from the menu slot to its contents link at scroll 0, menu closed. */
  flights: Map<string, Flight>;
};

const smooth = (t: number) => t * t * (3 - 2 * t);

export const openness = (dock: Dock, scroll: number) =>
  dock.length > 0 ? clamp(0, 1, (scroll - dock.start) / dock.length) : 1;

/** Where a section link sits relative to its menu slot; `away` is 1 in the contents and 0 in the menu. */
export function flightAt(dock: Dock | null, id: string, scroll: number) {
  const flight = dock?.flights.get(id);
  if (!dock || !flight) return { dx: 0, y: 0, scale: 1, away: 0 };
  const y = Math.max(0, flight.distance - scroll);
  // Short flights need the whole distance to move sideways.
  const settle = dock.length > SETTLE_DISTANCE ? SETTLE_DISTANCE : 0;
  const away = dock.length > 0 ? smooth(clamp(0, 1, (y - settle) / (dock.length - settle))) : Number(y > 0);
  return { dx: flight.dx, y, scale: flight.scale, away };
}

export const contentsLink = (contents: HTMLElement | null, id: string) =>
  contents?.querySelector<HTMLElement>(`[data-toc-section="${CSS.escape(id)}"]`);

export function measureDock(menu: HTMLElement, canvas: HTMLElement, contents: HTMLElement | null): Dock | null {
  const row = menu.querySelector<HTMLElement>('[data-slot="notebook-menu-row"]');
  if (!row || !contents?.offsetParent) return null;

  // The dock overlays the canvas, so scrolling never changes the canvas origin.
  const scroll = canvas.scrollTop;
  const flights = new Map<string, Flight>();
  for (const slot of row.querySelectorAll<HTMLElement>('[data-section-slot]')) {
    const id = slot.dataset.sectionSlot!;
    const link = contentsLink(contents, id);
    const label = slot.querySelector('a');
    if (!link || !label) continue;
    const from = link.getBoundingClientRect();
    const to = slot.getBoundingClientRect();
    flights.set(id, {
      dx: from.left - to.left - parseFloat(getComputedStyle(label).paddingLeft),
      distance: from.top + from.height / 2 + scroll - (to.top + to.height / 2),
      scale: parseFloat(getComputedStyle(link).fontSize) / parseFloat(getComputedStyle(label).fontSize),
    });
  }
  if (!flights.size) return null;

  const firstDock = Math.min(...[...flights.values()].map(({ distance }) => distance));
  const length = Math.min(DOCK_DISTANCE, firstDock);
  return { start: firstDock - length, length, flights };
}
