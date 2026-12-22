import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const themePath = fileURLToPath(import.meta.resolve('@stopdividingbyfour/ui/globals.css'));
const light = readFileSync(themePath, 'utf8').match(/^:root \{([^}]*)\}/m)?.[1] ?? '';

function lightColor(name) {
  const value = light.match(new RegExp(`--${name}: (#[0-9a-f]{6});`))?.[1];
  if (!value) throw new Error(`Missing hex color --${name} in ${themePath}`);
  return value;
}

/** Light theme values for social cards, whose renderer cannot read CSS variables. */
export const socialCardColors = {
  card: lightColor('card'),
  foreground: lightColor('foreground'),
  mutedForeground: lightColor('muted-foreground'),
  primary: lightColor('primary'),
  destructive: lightColor('destructive'),
};
