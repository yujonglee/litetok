import { Tabs, TabsContent, TabsList, TabsTrigger } from '@litetok/ui/components/tabs';
import { cn } from '@litetok/ui/lib/utils';
import type { ReactNode } from 'react';
import { useLocalStorage } from 'usehooks-ts';

export type QuickstartLanguage = {
  value: string;
  label: string;
};

// Each language's panel arrives as an Astro slot named after its `value`.
export type QuickstartProps = {
  languages: readonly QuickstartLanguage[];
  className?: string;
  [slot: string]: ReactNode | readonly QuickstartLanguage[];
};

const raw = (value: string) => value;

export function Quickstart({ languages, className, ...panels }: QuickstartProps) {
  const [saved, save] = useLocalStorage('quickstart:language', languages[0].value, { initializeWithValue: false, serializer: raw, deserializer: raw });
  const value = languages.some(language => language.value === saved) ? saved : languages[0].value;

  return (
    <Tabs value={value} onValueChange={next => save(String(next))} className={cn('gap-3', className)}>
      <TabsList aria-label="Language" className="border border-border">
        {languages.map(language => (
          <TabsTrigger key={language.value} value={language.value} className="px-3 font-mono text-xs">{language.label}</TabsTrigger>
        ))}
      </TabsList>
      {languages.map(language => (
        <TabsContent key={language.value} value={language.value} keepMounted className="overflow-hidden rounded-lg border border-border-strong bg-muted">
          {panels[language.value] as ReactNode}
        </TabsContent>
      ))}
    </Tabs>
  );
}
