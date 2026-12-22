const options = {
  language: ['python', 'js', 'ts', 'rust'],
  syntax: ['ts', 'js'],
  runtime: ['wasm', 'node'],
} as const;

export type Choices = { [Group in keyof typeof options]: (typeof options)[Group][number] };

export const defaults: Choices = { language: 'python', syntax: 'ts', runtime: 'wasm' };

export function choose(choices: Choices, group: keyof Choices, value: string): Choices {
  if (!(options[group] as readonly string[] | undefined)?.includes(value)) return choices;
  const next = { ...choices, [group]: value };
  // A guide offers JavaScript and TypeScript as languages, the reference as syntaxes.
  if (group === 'language' && (value === 'js' || value === 'ts')) next.syntax = value;
  if (group === 'syntax' && (next.language === 'js' || next.language === 'ts')) next.language = value as 'js' | 'ts';
  return next;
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

export function isVisible(panel: { codes?: string; runtime?: string }, code: string, runtime: string) {
  return !!panel.codes?.split(' ').includes(code) && (!panel.runtime || panel.runtime === runtime);
}
