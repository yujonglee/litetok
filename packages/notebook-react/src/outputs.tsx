import type { Display, Output } from '@litetok/notebook-core';
import { cn } from '@litetok/ui/lib/utils';
import * as m from 'motion/react-m';
import { BarChartOutput, LineChartOutput } from './chart-output.tsx';
import { quickFade } from './motion.tsx';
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
    <m.div
      key={revision}
      data-slot="outputs"
      initial={revision > 0 ? { opacity: 0, y: 4 } : false}
      animate={{ opacity: 1, y: 0 }}
      transition={quickFade}
      className={cn('flex flex-col font-mono text-[13px] leading-6', className)}
    >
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
    </m.div>
  );
}
