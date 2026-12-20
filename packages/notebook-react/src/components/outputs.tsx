import type { Display, GridDisplay, Output, TabsDisplay } from '@litetok/notebook-core';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@litetok/ui/components/tabs';
import { cn } from '@litetok/ui/lib/utils';
import * as m from 'motion/react-m';
import { BarChartOutput, LineChartOutput } from './chart-output.tsx';
import { TableOutput } from './table-output.tsx';

const tone = {
  result: 'text-foreground',
  log: 'text-muted-foreground',
  error: 'text-destructive',
} as const;

const gridCols = {
  1: 'grid-cols-1',
  2: 'grid-cols-1 md:grid-cols-2',
  3: 'grid-cols-1 md:grid-cols-3',
  4: 'grid-cols-1 sm:grid-cols-2 lg:grid-cols-4',
} as const;

function TabsOutput({ display }: { display: TabsDisplay }) {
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
            <DisplayOutput key={itemIndex} display={item} />
          ))}
        </TabsContent>
      ))}
    </Tabs>
  );
}

function GridOutput({ display }: { display: GridDisplay }) {
  return (
    <div data-slot="grid-output" className={cn('grid gap-4', gridCols[display.columns])}>
      {display.items.map((slot, index) => (
        <div key={index} className="flex min-w-0 flex-col gap-3">
          {slot.map((item, itemIndex) => (
            <DisplayOutput key={itemIndex} display={item} />
          ))}
        </div>
      ))}
    </div>
  );
}

function DisplayOutput({ display }: { display: Display }) {
  switch (display.type) {
    case 'line-chart':
      return <LineChartOutput display={display} />;
    case 'bar-chart':
      return <BarChartOutput display={display} />;
    case 'table':
      return <TableOutput display={display} />;
    case 'tabs':
      return <TabsOutput display={display} />;
    case 'grid':
      return <GridOutput display={display} />;
  }
}

export type OutputsProps = {
  outputs: readonly Output[];
  revision?: number;
  className?: string;
};

export function Outputs({ outputs, revision = 0, className }: OutputsProps) {
  if (outputs.length === 0) return null;
  return (
    <div data-slot="outputs" className={cn('relative flex flex-col font-mono text-[13px] leading-6', className)}>
      {revision > 0 && (
        <m.div
          key={revision}
          aria-hidden="true"
          initial={{ opacity: 0.14 }}
          animate={{ opacity: 0 }}
          transition={{ duration: 0.35, ease: 'easeOut' }}
          className="pointer-events-none absolute inset-0 rounded-md bg-primary"
        />
      )}
      {outputs.map((output, index) =>
        output.kind === 'display' ? (
          <div key={index} className="py-2 first:pt-0 last:pb-0">
            <DisplayOutput display={output.display} />
          </div>
        ) : (
          <div key={index} className={cn('whitespace-pre-wrap', tone[output.kind])}>
            {output.text}
          </div>
        ),
      )}
    </div>
  );
}
