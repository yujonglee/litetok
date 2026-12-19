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

const column = 'px-3 text-right font-normal first:pl-0 first:text-left';
const tones = { primary: 'text-primary', subtle: 'text-subtle-foreground' } as const;
const text = (cell: Cell) => (typeof cell === 'string' ? cell : cell.text);
const tone = (cell: Cell) => (typeof cell === 'string' ? undefined : tones[cell.tone]);

function Grid({ display }: { display: TableDisplay }) {
  return (
    <Table className="font-mono text-[13px] tabular-nums">
      <TableCaption className="sr-only">{display.caption}</TableCaption>
      <TableHeader>
        <TableRow>
          {display.columns.map((name) => (
            <TableHead key={name} scope="col" className={cn(column, 'text-subtle-foreground')}>
              {name}
            </TableHead>
          ))}
        </TableRow>
      </TableHeader>
      <TableBody>
        {display.rows.map(([head, ...cells], row) => (
          <TableRow key={row}>
            <TableHead scope="row" className={cn(column, tone(head))}>
              {text(head)}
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
  if (!display.collapsed) return <Grid display={display} />;
  return (
    <details data-slot="table-output" className="border-t border-border pt-3">
      <summary className="w-fit cursor-pointer font-mono text-xs text-subtle-foreground hover:text-foreground">
        {display.caption}
      </summary>
      <div className="mt-3">
        <Grid display={display} />
      </div>
    </details>
  );
}
