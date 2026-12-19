import type { Display, Output } from '@litetok/notebook-core';
import { cn } from '@litetok/ui/lib/utils';
import * as m from 'motion/react-m';
import { BarChartOutput, LineChartOutput } from './chart-output.tsx';
import { TableOutput } from './table-output.tsx';

const tone = {
  result: 'text-foreground',
  log: 'text-muted-foreground',
  error: 'text-destructive',
} as const;

function DisplayOutput({ display }: { display: Display }) {
  switch (display.type) {
    case 'line-chart':
      return <LineChartOutput display={display} />;
    case 'bar-chart':
      return <BarChartOutput display={display} />;
    case 'table':
      return <TableOutput display={display} />;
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
