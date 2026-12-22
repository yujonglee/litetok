/**
 * Restores the scroll position of the notebook canvas on Back and Forward.
 * Astro's router does this for the window only, and here the canvas scrolls.
 */
const canvasSelector = '[data-slot="notebook-canvas"]';
const positions = new Map<number, number>();
let path = location.pathname;
let restore = false;

function restorePosition() {
  // A position that was never recorded is the top, unless the router moves to a section.
  const top = positions.get(history.state?.index) ?? (location.hash ? undefined : 0);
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
  if (event.isTrusted && location.pathname === path) restorePosition();
});

// Back to the same path can still replace the canvas, so this does not depend on the path.
document.addEventListener('astro:before-preparation', ({ navigationType }) => {
  restore = navigationType === 'traverse';
});

document.addEventListener('astro:after-swap', () => {
  path = location.pathname;
  if (restore) restorePosition();
  else positions.delete(history.state?.index);
  restore = false;
});
