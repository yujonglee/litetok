import * as CodeTabs from '@stopdividingbyfour/ui/components/code-tabs';
import type { ReactNode } from 'react';

const languages = [
  { value: 'js', label: 'JS/TS' },
  { value: 'python', label: 'Python' },
  { value: 'rust', label: 'Rust' },
] as const;

// Each language's panel arrives as an Astro slot named after its value.
export type QuickstartProps = Record<(typeof languages)[number]['value'], ReactNode> & { className?: string };

export function Quickstart({ className, ...panels }: QuickstartProps) {
  const selection = CodeTabs.useStoredTab(
    'quickstart:language',
    languages.map((language) => language.value),
  );
  return (
    <CodeTabs.Root className={className} {...selection}>
      <CodeTabs.List aria-label="Language">
        {languages.map(({ value, label }) => (
          <CodeTabs.Trigger key={value} value={value}>
            {label}
          </CodeTabs.Trigger>
        ))}
      </CodeTabs.List>
      {languages.map(({ value }) => (
        <CodeTabs.Content key={value} value={value}>
          {panels[value]}
        </CodeTabs.Content>
      ))}
    </CodeTabs.Root>
  );
}
