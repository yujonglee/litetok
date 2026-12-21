import {
  builtinCatalog,
  type BuiltinCatalogSchema,
  type CatalogDisplayMap,
  type CatalogSchema,
  type Display,
  type DisplayCatalog,
  type DisplayNode,
  type GridDisplay,
  type TabsDisplay,
} from '@stopdividingbyfour/notebook-core';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@stopdividingbyfour/ui/components/tabs';
import { cn, cva } from '@stopdividingbyfour/ui/lib/utils';
import { createContext, Fragment, useContext, type ReactNode } from 'react';
import { BarChartOutput, LineChartOutput } from './chart-output.tsx';
import { TableOutput } from './table-output.tsx';

export interface DisplayComponentProps<TDisplay extends DisplayNode = DisplayNode> {
  readonly display: TDisplay;
  readonly render: (display: Display) => ReactNode;
}

export type DisplayComponent<TDisplay extends DisplayNode = DisplayNode> = (
  props: DisplayComponentProps<TDisplay>,
) => ReactNode;

export type DisplayRegistry<TSchema extends CatalogSchema = CatalogSchema> = {
  readonly [K in keyof TSchema & string]: DisplayComponent<CatalogDisplayMap<TSchema>[K]>;
};

export type AnyDisplayRegistry = Readonly<Record<string, DisplayComponent<never>>>;

export function defineRegistry<TSchema extends CatalogSchema>(
  _catalog: DisplayCatalog<TSchema>,
  components: DisplayRegistry<TSchema>,
): DisplayRegistry<TSchema> {
  return components;
}

export function extendRegistry<TBase extends AnyDisplayRegistry, TExtra extends CatalogSchema>(
  base: TBase,
  _catalog: DisplayCatalog<TExtra>,
  overrides: Partial<DisplayRegistry<TExtra>>,
): TBase & Partial<DisplayRegistry<TExtra>> {
  return { ...base, ...overrides };
}

const gridOutputVariants = cva('grid gap-4', {
  variants: {
    columns: {
      1: 'grid-cols-1',
      2: 'grid-cols-1 md:grid-cols-2',
      3: 'grid-cols-1 md:grid-cols-3',
      4: 'grid-cols-1 sm:grid-cols-2 lg:grid-cols-4',
    },
  },
  defaultVariants: {
    columns: 1,
  },
});

function TabsOutput({ display, render }: DisplayComponentProps<TabsDisplay>) {
  const defaultIndex =
    display.tabs.length > 0 ? Math.min(Math.max(display.defaultIndex ?? 0, 0), display.tabs.length - 1) : 0;
  const defaultValue = String(defaultIndex);
  return (
    <Tabs key={defaultValue} data-slot="tabs-output" defaultValue={defaultValue} className="min-w-0">
      <TabsList>
        {display.tabs.map((tab, index) => (
          <TabsTrigger key={`${tab.label}-${index}`} value={String(index)} className="font-mono text-xs">
            {tab.label}
          </TabsTrigger>
        ))}
      </TabsList>
      {display.tabs.map((tab, index) => (
        <TabsContent key={`${tab.label}-${index}`} value={String(index)} className="flex flex-col gap-3 pt-2">
          {tab.items.map((item, itemIndex) => (
            <Fragment key={itemIndex}>{render(item)}</Fragment>
          ))}
        </TabsContent>
      ))}
    </Tabs>
  );
}

function GridOutput({ display, render }: DisplayComponentProps<GridDisplay>) {
  return (
    <div data-slot="grid-output" className={cn(gridOutputVariants({ columns: display.columns }))}>
      {display.items.map((slot, index) => (
        <div key={index} className="flex min-w-0 flex-col gap-3">
          {slot.map((item, itemIndex) => (
            <Fragment key={itemIndex}>{render(item)}</Fragment>
          ))}
        </div>
      ))}
    </div>
  );
}

function UnknownDisplay({ display }: { display: Display }) {
  return (
    <div
      data-slot="unknown-display"
      className="rounded-md border border-border bg-muted/50 px-3 py-2 font-mono text-xs text-muted-foreground"
    >
      Unsupported display type: {display.type}
    </div>
  );
}

export const defaultDisplayRegistry: DisplayRegistry<BuiltinCatalogSchema> = defineRegistry(builtinCatalog, {
  'line-chart': LineChartOutput,
  'bar-chart': BarChartOutput,
  table: TableOutput,
  tabs: TabsOutput,
  grid: GridOutput,
});

const DisplayRegistryContext = createContext<AnyDisplayRegistry>(defaultDisplayRegistry);

export type DisplayRegistryProviderProps = {
  registry: AnyDisplayRegistry;
  children: ReactNode;
};

export function DisplayRegistryProvider({ registry, children }: DisplayRegistryProviderProps) {
  return <DisplayRegistryContext.Provider value={registry}>{children}</DisplayRegistryContext.Provider>;
}

export function useDisplayRegistry(override?: AnyDisplayRegistry): AnyDisplayRegistry {
  const inherited = useContext(DisplayRegistryContext);
  return override ?? inherited;
}

export type DisplayRendererProps = {
  display: Display;
  registry?: AnyDisplayRegistry;
};

export function DisplayRenderer({ display, registry }: DisplayRendererProps) {
  const active = useDisplayRegistry(registry);
  const Component = Object.hasOwn(active, display.type)
    ? (active[display.type] as DisplayComponent<Display> | undefined)
    : undefined;
  if (!Component) return <UnknownDisplay display={display} />;
  return <Component display={display} render={(child) => <DisplayRenderer display={child} registry={active} />} />;
}
