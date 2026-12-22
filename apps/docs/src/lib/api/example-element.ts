import { type Choices, choose, defaults, isVisible, readChoices } from './choices.ts';

const storageKey = 'api-example';

function stored(): Choices {
  try {
    return readChoices(localStorage.getItem(storageKey));
  } catch {
    return defaults;
  }
}

let choices = stored();

/** Shows the chosen language, syntax and runtime, and keeps every example on the page in step. */
class ApiExample extends HTMLElement {
  connectedCallback() {
    this.addEventListener('click', this.onClick);
    this.addEventListener('pointerover', this.onHover);
    this.render();
  }

  render() {
    for (const button of this.querySelectorAll<HTMLButtonElement>('button[data-group]')) {
      const { group, value } = button.dataset;
      button.setAttribute('aria-pressed', String(choices[group as keyof Choices] === value));
    }
    const code = this.querySelector('[data-group="language"]') ? choices.language : choices.syntax;
    for (const panel of this.querySelectorAll<HTMLElement>('[data-codes]')) {
      panel.hidden = !isVisible(panel.dataset, code, choices.runtime);
    }
  }

  onClick = (event: Event) => {
    const button = (event.target as Element).closest<HTMLButtonElement>('button[data-group]');
    if (!button) return;
    const top = this.getBoundingClientRect().top;
    choices = choose(choices, button.dataset.group as keyof Choices, button.dataset.value ?? '');
    try {
      localStorage.setItem(storageKey, JSON.stringify(choices));
    } catch {}
    for (const example of document.querySelectorAll<ApiExample>('api-example')) example.render();
    // Examples above this one may have changed height.
    this.closest('[data-slot="notebook-canvas"]')?.scrollBy({
      top: this.getBoundingClientRect().top - top,
      behavior: 'instant',
    });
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
