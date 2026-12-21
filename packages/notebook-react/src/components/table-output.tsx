import type { Table as TableDisplay, TableCell as Cell } from '@stopdividingbyfour/notebook-core';
import { DataTable, type ColumnDef, type SortingFn } from '@stopdividingbyfour/ui/components/data-table';
import { MotionProvider, quickFade } from '@stopdividingbyfour/ui/lib/motion';
import { focusRing } from '@stopdividingbyfour/ui/lib/styles';
import { cn, cva } from '@stopdividingbyfour/ui/lib/utils';
import { ChevronRight } from 'lucide-react';
import { AnimatePresence } from 'motion/react';
import * as m from 'motion/react-m';
import { useId, useMemo, useState } from 'react';
import { useIsClient } from 'usehooks-ts';

const tableCellVariants = cva(
  'px-2 py-1.5 text-right font-normal first:pl-0 first:text-left last:pr-0 sm:px-3 sm:py-2',
  {
    variants: {
      slot: {
        header: 'h-9 text-muted-foreground sm:h-10',
        cell: '',
      },
    },
    defaultVariants: {
      slot: 'cell',
    },
  },
);

const tableCellToneVariants = cva('', {
  variants: {
    tone: {
      primary: 'text-primary',
      subtle: 'text-muted-foreground',
    },
  },
});

const text = (cell: Cell) => (typeof cell === 'string' ? cell : cell.text);
const tone = (cell: Cell) => (typeof cell === 'string' ? undefined : tableCellToneVariants({ tone: cell.tone }));

const UNIT_SCALE: Readonly<Record<string, number>> = {
  ns: 1e-9,
  µs: 1e-6,
  us: 1e-6,
  ms: 1e-3,
  s: 1,
  B: 1,
  KiB: 1024,
  MiB: 1024 ** 2,
  GiB: 1024 ** 3,
};

function parseSortableNumber(raw: string): number | null {
  const trimmed = raw.trim();
  if (!trimmed || trimmed === '—') return null;
  const match = /^(-?[\d,]+(?:\.\d+)?)\s*(%|ns|µs|us|ms|s|B|KiB|MiB|GiB)?$/.exec(trimmed);
  if (!match) return null;
  const value = Number(match[1]?.replaceAll(',', ''));
  if (!Number.isFinite(value)) return null;
  const unit = match[2];
  return unit && unit in UNIT_SCALE ? value * (UNIT_SCALE[unit] ?? 1) : value;
}

const unitAwareSort: SortingFn<readonly Cell[]> = (rowA, rowB, columnId) => {
  const leftRaw = String(rowA.getValue(columnId) ?? '');
  const rightRaw = String(rowB.getValue(columnId) ?? '');
  const leftNum = parseSortableNumber(leftRaw);
  const rightNum = parseSortableNumber(rightRaw);
  if (leftNum !== null && rightNum !== null) return leftNum - rightNum;
  if (leftNum !== null) return -1;
  if (rightNum !== null) return 1;
  return leftRaw.localeCompare(rightRaw, undefined, { numeric: true });
};

function Grid({ display }: { display: TableDisplay }) {
  const interactive = display.interactive;
  const columns = useMemo<ColumnDef<readonly Cell[], string | undefined>[]>(
    () =>
      display.columns.map((name, colIndex) => ({
        id: `col-${colIndex}`,
        header: name,
        accessorFn: (row) => {
          const raw = text(row[colIndex] ?? '').trim();
          return !raw || raw === '—' ? undefined : raw;
        },
        sortUndefined: 'last',
        sortingFn: unitAwareSort,
        enableHiding: colIndex > 0,
        meta: { align: colIndex > 0 ? 'right' : 'left' },
        cell: ({ row }) => {
          const cell = row.original[colIndex] ?? '';
          const cellTone = tone(cell);
          return cellTone ? <span className={cellTone}>{text(cell)}</span> : text(cell);
        },
      })),
    [display.columns],
  );

  const data = useMemo(() => [...display.rows], [display.rows]);

  return (
    <DataTable
      columns={columns}
      data={data}
      caption={display.caption}
      filterable={Boolean(interactive?.filterable)}
      filterLabel={`Filter ${display.caption}`}
      sortable={Boolean(interactive?.sortable)}
      columnVisibility={Boolean(interactive) && display.columns.length > 2}
      pageSize={interactive?.rowsPerPage}
      firstColumnAsRowHeader
      tableClassName="font-mono text-xs tabular-nums sm:text-[13px]"
      headerCellClassName={tableCellVariants({ slot: 'header' })}
      cellClassName={tableCellVariants({ slot: 'cell' })}
    />
  );
}

export function TableOutput({ display }: { display: TableDisplay }) {
  const hydrated = useIsClient();
  const [open, setOpen] = useState(false);
  const panelId = useId();

  if (!display.collapsed) {
    return (
      <div data-slot="table-output">
        <Grid display={display} />
      </div>
    );
  }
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
    <MotionProvider>
      <div data-slot="table-output" className="border-t border-border pt-3">
        <button
          type="button"
          data-state={open ? 'open' : 'closed'}
          aria-expanded={open}
          aria-controls={panelId}
          onClick={() => setOpen((current) => !current)}
          className={cn(
            'inline-flex cursor-pointer items-center gap-1.5 rounded font-mono text-xs text-muted-foreground transition-colors hover:text-foreground',
            focusRing,
          )}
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
    </MotionProvider>
  );
}
