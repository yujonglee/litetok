import { Tabs, TabsContent, TabsList, TabsTrigger } from '@litetok/ui/components/tabs';
import { cn } from '@litetok/ui/lib/utils';
import type { ComponentProps } from 'react';
import { useLocalStorage } from 'usehooks-ts';

const raw = (value: string) => value;

/** Spread onto Root to remember a selection. The first value is the SSR and stale-key fallback. */
export function useStoredTab(storageKey: string, values: readonly string[]) {
  const [saved, save] = useLocalStorage(storageKey, values[0] ?? '', {
    initializeWithValue: false,
    serializer: raw,
    deserializer: raw,
  });
  return {
    value: values.includes(saved) ? saved : (values[0] ?? null),
    onValueChange(next: string | null) {
      if (next !== null) save(next);
    },
  };
}

export type RootProps = ComponentProps<typeof Tabs>;
export type ListProps = ComponentProps<typeof TabsList>;
export type TriggerProps = ComponentProps<typeof TabsTrigger>;
export type ContentProps = ComponentProps<typeof TabsContent>;

export function Root({ className, ...props }: RootProps) {
  return <Tabs data-slot="code-tabs" className={cn('gap-3', className)} {...props} />;
}

/** Give the keyboard-navigable list an accessible name via aria-label or aria-labelledby. */
export function List({ className, ...props }: ListProps) {
  return <TabsList data-slot="code-tabs-list" className={cn('border border-border', className)} {...props} />;
}

export function Trigger({ className, ...props }: TriggerProps) {
  return <TabsTrigger data-slot="code-tabs-trigger" className={cn('px-3 font-mono text-xs', className)} {...props} />;
}

/** Keep editors mounted across tab changes so readers retain their edits. */
export function Content({ className, ...props }: ContentProps) {
  return (
    <TabsContent
      data-slot="code-tabs-content"
      keepMounted
      className={cn('overflow-hidden rounded-lg border border-border-strong bg-muted', className)}
      {...props}
    />
  );
}
