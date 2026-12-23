import type { HighlightedHtml } from '@stopdividingbyfour/notebook-core';
import { type Choices, choose, defaults, isVisible, readChoices, variantKey } from './choices.ts';

const storageKey = 'api-example';

function stored(): Choices {
  try {
    return readChoices(localStorage.getItem(storageKey));
  } catch {
    return defaults;
  }
}

function save(choices: Choices) {
  try {
    localStorage.setItem(storageKey, JSON.stringify(choices));
  } catch {}
}

type Snippets = Record<string, HighlightedHtml>;
const variants = new Map<string, Promise<Snippets>>();
let displayed = defaults;
let requested = defaults;

async function fetchSnippets(key: string): Promise<Snippets> {
  const response = await fetch(`/docs/examples/${key}.json`);
  if (!response.ok) throw new Error(`Examples returned ${response.status}`);
  const snippets = (await response.json()) as Snippets;
  for (const example of document.querySelectorAll<ApiExample>('api-example')) {
    if (typeof snippets[example.dataset.name!] !== 'string') throw new Error('Missing example');
  }
  return snippets;
}

function load(choices: Choices) {
  if (isVisible(choices, defaults)) return;
  const key = variantKey(choices);
  const cached = variants.get(key);
  if (cached) return cached;
  const request = fetchSnippets(key).catch((error) => {
    variants.delete(key);
    throw error;
  });
  variants.set(key, request);
  return request;
}

async function select(choices: Choices, source?: ApiExample) {
  requested = choices;
  const examples = document.querySelectorAll<ApiExample>('api-example');
  for (const example of examples) {
    example.querySelector<HTMLElement>('[role="alert"]')!.hidden = true;
    example.removeAttribute('aria-busy');
  }
  // Selecting the current variant also cancels a pending switch without replacing the code.
  if (isVisible(choices, displayed)) {
    if (source) save(choices);
    return;
  }
  source?.setAttribute('aria-busy', 'true');
  let snippets: Snippets | undefined;
  try {
    snippets = await load(choices);
  } catch {
    if (requested !== choices) return;
    requested = displayed;
    source?.removeAttribute('aria-busy');
    if (source) source.querySelector<HTMLElement>('[role="alert"]')!.hidden = false;
    return;
  }
  // A later click may have selected another combination while this one loaded.
  if (requested !== choices) return;
  source?.removeAttribute('aria-busy');
  const top = source?.getBoundingClientRect().top;
  displayed = choices;
  for (const example of examples) example.render(choices, snippets?.[example.dataset.name!]);
  if (source && top !== undefined) {
    // Examples above this one may have changed height.
    source.closest('[data-slot="notebook-canvas"]')?.scrollBy({
      top: source.getBoundingClientRect().top - top,
      behavior: 'instant',
    });
    save(choices);
  }
}

/** Shows the chosen syntax and runtime, and keeps every example on the page in step. */
class ApiExample extends HTMLElement {
  original?: HTMLElement;

  connectedCallback() {
    this.addEventListener('click', this.onClick);
    this.addEventListener('pointerover', this.onHover);
  }

  render(choices: Choices, html?: HighlightedHtml) {
    for (const button of this.querySelectorAll<HTMLButtonElement>('button[data-group]')) {
      const { group, value } = button.dataset;
      button.setAttribute('aria-pressed', String(choices[group as keyof Choices] === value));
    }
    const block = this.querySelector<HTMLElement>('[data-slot="code-block"]')!;
    this.original ??= block;
    if (!html) {
      block.replaceWith(this.original);
      return;
    }
    const next = this.original.cloneNode(false) as HTMLElement;
    next.innerHTML = html;
    block.replaceWith(next);
  }

  onClick = (event: Event) => {
    const button = (event.target as Element).closest<HTMLButtonElement>('button[data-group]');
    if (!button) return;
    void select(choose(requested, button.dataset.group as keyof Choices, button.dataset.value ?? ''), this);
  };

  // The code scrolls sideways, which would clip a popup positioned inside it.
  onHover = (event: Event) => {
    const token = (event.target as Element).closest<HTMLElement>('.twoslash-hover');
    const popup = token?.querySelector<HTMLElement>('.twoslash-popup-container');
    if (!token || !popup || popup.contains(event.target as Node)) return;
    const { left, bottom, top } = token.getBoundingClientRect();
    const { width, height } = popup.getBoundingClientRect();
    popup.style.left = `${Math.max(8, Math.min(left, document.documentElement.clientWidth - width - 8))}px`;
    popup.style.top = `${bottom + height > window.innerHeight && top > height ? top - height : bottom}px`;
  };
}

if (!customElements.get('api-example')) customElements.define('api-example', ApiExample);

const saved = stored();
if (!isVisible(saved, defaults)) void select(saved);
