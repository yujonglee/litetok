/**
 * Restores the scroll position of the notebook canvas on Back and Forward.
 * Astro's router does this for the window only, and here the canvas scrolls.
 */
const canvasSelector = '[data-slot="notebook-canvas"]';
const positions = new Map<number, number>();
let path = location.pathname;
let restore = false;

function restorePosition() {
  const top = positions.get(history.state?.index);
  if (top !== undefined) document.querySelector(canvasSelector)?.scrollTo({ top, behavior: 'instant' });
}

document.addEventListener(
  'scroll',
  ({ target }) => {
    const index = history.state?.index;
    if (index !== undefined && target instanceof Element && target.matches(canvasSelector)) {
      positions.set(index, target.scrollTop);
    }
  },
  { capture: true, passive: true },
);

addEventListener('popstate', (event) => {
  // The router sends its own popstate after it follows a link to a section.
  if (!event.isTrusted) return;
  if (location.pathname === path) restorePosition();
  else restore = true;
});

document.addEventListener('astro:after-swap', () => {
  path = location.pathname;
  if (restore) restorePosition();
  restore = false;
});
