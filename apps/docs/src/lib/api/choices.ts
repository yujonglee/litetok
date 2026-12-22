const options = {
  syntax: ['ts', 'js'],
  runtime: ['wasm', 'node'],
} as const;

export type Choices = { [Group in keyof typeof options]: (typeof options)[Group][number] };

export const defaults: Choices = { syntax: 'ts', runtime: 'wasm' };

export function variantKey({ syntax, runtime }: Choices) {
  return `${syntax}-${runtime}`;
}

export function choose(choices: Choices, group: keyof Choices, value: string): Choices {
  if (!(options[group] as readonly string[] | undefined)?.includes(value)) return choices;
  return { ...choices, [group]: value };
}

export function readChoices(json: string | null): Choices {
  let saved: unknown;
  try {
    saved = JSON.parse(json ?? '{}');
  } catch {
    return defaults;
  }
  return Object.entries(saved ?? {}).reduce(
    (choices, [group, value]) => choose(choices, group as keyof Choices, String(value)),
    defaults,
  );
}

export function isVisible(panel: { syntax?: string; runtime?: string }, choices: Choices) {
  return panel.syntax === choices.syntax && panel.runtime === choices.runtime;
}
