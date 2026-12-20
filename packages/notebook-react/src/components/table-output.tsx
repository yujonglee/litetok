import type { Table as TableDisplay, TableCell as Cell } from '@litetok/notebook-core';
import {
  Table,
  TableBody,
  TableCaption,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@litetok/ui/components/table';
import { cn } from '@litetok/ui/lib/utils';
import { ChevronRight } from 'lucide-react';
import { AnimatePresence } from 'motion/react';
import * as m from 'motion/react-m';
import { useId, useState } from 'react';
import { useIsClient } from 'usehooks-ts';
import { quickFade } from '@litetok/ui/lib/motion';

const column =
  'px-2 py-1.5 text-right font-normal first:sticky first:left-0 first:z-10 first:bg-surface first:pr-3 first:pl-0 first:text-left last:pr-0 sm:px-3 sm:py-2';
const tones = { primary: 'text-primary', subtle: 'text-muted-foreground' } as const;
const text = (cell: Cell) => (typeof cell === 'string' ? cell : cell.text);
const tone = (cell: Cell) => (typeof cell === 'string' ? undefined : tones[cell.tone]);

function Grid({ display }: { display: TableDisplay }) {
  return (
    <Table className="font-mono text-xs tabular-nums sm:text-[13px]">
      <TableCaption className="sr-only">{display.caption}</TableCaption>
      <TableHeader>
        <TableRow>
          {display.columns.map((name, index) => (
            <TableHead key={name} scope="col" className={cn(column, 'h-9 text-muted-foreground sm:h-10')}>
              {index === 0 ? (
                <span className="block max-w-36 truncate sm:max-w-none" title={name}>
                  {name}
                </span>
              ) : (
                name
              )}
            </TableHead>
          ))}
        </TableRow>
      </TableHeader>
      <TableBody>
        {display.rows.map(([head = '', ...cells], row) => (
          <TableRow key={row}>
            <TableHead scope="row" className={cn(column, tone(head))}>
              <span className="block max-w-36 truncate sm:max-w-none" title={text(head)}>
                {text(head)}
              </span>
            </TableHead>
            {cells.map((cell, at) => (
              <TableCell key={at} className={cn(column, tone(cell))}>
                {text(cell)}
              </TableCell>
            ))}
          </TableRow>
        ))}
      </TableBody>
    </Table>
  );
}

export function TableOutput({ display }: { display: TableDisplay }) {
  const hydrated = useIsClient();
  const [open, setOpen] = useState(false);
  const panelId = useId();

  if (!display.collapsed) return <Grid display={display} />;
  if (!hydrated) {
    return (
      <details data-slot="table-output" className="border-t border-border pt-3">
        <summary className="w-fit cursor-pointer font-mono text-xs text-muted-foreground hover:text-foreground">
          {display.caption}
        </summary>
        <div className="pt-3">
          <Grid display={display} />
        </div>
      </details>
    );
  }
  return (
    <div data-slot="table-output" className="border-t border-border pt-3">
      <button
        type="button"
        aria-expanded={open}
        aria-controls={panelId}
        onClick={() => setOpen((current) => !current)}
        className="inline-flex cursor-pointer items-center gap-1.5 font-mono text-xs text-muted-foreground transition-colors hover:text-foreground"
      >
        <m.span aria-hidden="true" animate={{ rotate: open ? 90 : 0 }} transition={quickFade} className="inline-flex">
          <ChevronRight className="size-3.5" />
        </m.span>
        {display.caption}
      </button>
      <AnimatePresence initial={false}>
        {open && (
          <m.div
            id={panelId}
            initial={{ height: 0, opacity: 0 }}
            animate={{ height: 'auto', opacity: 1 }}
            exit={{ height: 0, opacity: 0 }}
            transition={quickFade}
            className="overflow-hidden"
          >
            <div className="pt-3">
              <Grid display={display} />
            </div>
          </m.div>
        )}
      </AnimatePresence>
    </div>
  );
}
