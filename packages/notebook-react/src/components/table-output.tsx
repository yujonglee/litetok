import type { Table as TableDisplay, TableCell as Cell } from '@litetok/notebook-core';
import { Button } from '@litetok/ui/components/button';
import { Input } from '@litetok/ui/components/input';
import {
  Table,
  TableBody,
  TableCaption,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@litetok/ui/components/table';
import { quickFade } from '@litetok/ui/lib/motion';
import { cn } from '@litetok/ui/lib/utils';
import { ArrowDown, ArrowUp, ArrowUpDown, ChevronLeft, ChevronRight, Search } from 'lucide-react';
import { AnimatePresence } from 'motion/react';
import * as m from 'motion/react-m';
import { useId, useMemo, useState } from 'react';
import { useIsClient } from 'usehooks-ts';

const column = 'px-2 py-1.5 text-right font-normal first:pl-0 first:text-left last:pr-0 sm:px-3 sm:py-2';
const tones = { primary: 'text-primary', subtle: 'text-muted-foreground' } as const;
const text = (cell: Cell) => (typeof cell === 'string' ? cell : cell.text);
const tone = (cell: Cell) => (typeof cell === 'string' ? undefined : tones[cell.tone]);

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

function compareCells(leftRaw: string, rightRaw: string, direction: 'asc' | 'desc'): number {
  const leftEmpty = !leftRaw.trim() || leftRaw.trim() === '—';
  const rightEmpty = !rightRaw.trim() || rightRaw.trim() === '—';
  if (leftEmpty && rightEmpty) return 0;
  if (leftEmpty) return 1;
  if (rightEmpty) return -1;
  const factor = direction === 'desc' ? -1 : 1;
  const leftNum = parseSortableNumber(leftRaw);
  const rightNum = parseSortableNumber(rightRaw);
  if (leftNum !== null && rightNum !== null) return (leftNum - rightNum) * factor;
  if (leftNum !== null) return -1;
  if (rightNum !== null) return 1;
  return leftRaw.localeCompare(rightRaw, undefined, { numeric: true }) * factor;
}

type SortState = { readonly col: number; readonly dir: 'asc' | 'desc' } | null;

function Grid({ display }: { display: TableDisplay }) {
  const interactive = display.interactive;
  const filterable = Boolean(interactive?.filterable);
  const sortable = Boolean(interactive?.sortable);
  const rowsPerPage = interactive?.rowsPerPage;

  const [query, setQuery] = useState('');
  const [sort, setSort] = useState<SortState>(null);
  const [page, setPage] = useState(0);

  const filtered = useMemo(() => {
    if (!filterable) return display.rows;
    const q = query.trim().toLowerCase();
    if (!q) return display.rows;
    return display.rows.filter((row) => row.some((cell) => text(cell).toLowerCase().includes(q)));
  }, [display.rows, filterable, query]);

  const sorted = useMemo(() => {
    if (!sortable || !sort || sort.col >= display.columns.length) return filtered;
    return [...filtered].sort((a, b) => compareCells(text(a[sort.col] ?? ''), text(b[sort.col] ?? ''), sort.dir));
  }, [display.columns.length, filtered, sort, sortable]);

  const pageCount = rowsPerPage ? Math.max(1, Math.ceil(sorted.length / rowsPerPage)) : 1;
  const safePage = Math.min(page, pageCount - 1);
  const visibleRows = rowsPerPage ? sorted.slice(safePage * rowsPerPage, (safePage + 1) * rowsPerPage) : sorted;

  const toggleSort = (colIndex: number) => {
    setPage(0);
    setSort((current) => {
      if (!current || current.col !== colIndex) return { col: colIndex, dir: 'asc' };
      if (current.dir === 'asc') return { col: colIndex, dir: 'desc' };
      return null;
    });
  };

  return (
    <div className="flex flex-col gap-2">
      {filterable && (
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="relative w-full max-w-xs">
            <Search
              aria-hidden="true"
              className="pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2 text-muted-foreground"
            />
            <Input
              type="search"
              value={query}
              onChange={(event) => {
                setQuery(event.target.value);
                setPage(0);
              }}
              placeholder="Filter rows..."
              aria-label={`Filter ${display.caption}`}
              className="h-7 pl-8 font-mono text-xs"
            />
          </div>
          <span className="font-mono text-[11px] text-muted-foreground">
            {filtered.length === display.rows.length
              ? `${display.rows.length} rows`
              : `${filtered.length} of ${display.rows.length} rows`}
          </span>
        </div>
      )}

      <Table className="font-mono text-xs tabular-nums sm:text-[13px]">
        <TableCaption className="sr-only">{display.caption}</TableCaption>
        <TableHeader>
          <TableRow>
            {display.columns.map((name, colIndex) => {
              const activeSort = sortable && sort?.col === colIndex ? sort.dir : null;
              return (
                <TableHead
                  key={`${name}-${colIndex}`}
                  scope="col"
                  aria-sort={activeSort === 'asc' ? 'ascending' : activeSort === 'desc' ? 'descending' : undefined}
                  className={cn(column, 'h-9 text-muted-foreground sm:h-10')}
                >
                  {sortable ? (
                    <button
                      type="button"
                      onClick={() => toggleSort(colIndex)}
                      className={cn(
                        'inline-flex cursor-pointer items-center gap-1 transition-colors hover:text-foreground',
                        colIndex > 0 && 'flex-row-reverse',
                        activeSort && 'text-foreground',
                      )}
                    >
                      <span>{name}</span>
                      {activeSort === 'asc' ? (
                        <ArrowUp aria-hidden="true" className="size-3" />
                      ) : activeSort === 'desc' ? (
                        <ArrowDown aria-hidden="true" className="size-3" />
                      ) : (
                        <ArrowUpDown aria-hidden="true" className="size-3 opacity-40" />
                      )}
                    </button>
                  ) : (
                    name
                  )}
                </TableHead>
              );
            })}
          </TableRow>
        </TableHeader>
        <TableBody>
          {visibleRows.length === 0 ? (
            <TableRow>
              <TableCell colSpan={display.columns.length} className="py-4 text-center text-xs text-muted-foreground">
                No matching rows.
              </TableCell>
            </TableRow>
          ) : (
            visibleRows.map(([head = '', ...cells], row) => (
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
            ))
          )}
        </TableBody>
      </Table>

      {rowsPerPage && pageCount > 1 && (
        <div className="flex items-center justify-between gap-2 border-t border-border pt-2 font-mono text-[11px] text-muted-foreground">
          <span>
            {safePage * rowsPerPage + 1}–{Math.min((safePage + 1) * rowsPerPage, sorted.length)} of {sorted.length}
          </span>
          <div className="flex items-center gap-1">
            <Button
              size="xs"
              variant="ghost"
              disabled={safePage === 0}
              onClick={() => setPage((current) => Math.max(0, current - 1))}
            >
              <ChevronLeft aria-hidden="true" className="size-3.5" />
              Prev
            </Button>
            <Button
              size="xs"
              variant="ghost"
              disabled={safePage >= pageCount - 1}
              onClick={() => setPage((current) => Math.min(pageCount - 1, current + 1))}
            >
              Next
              <ChevronRight aria-hidden="true" className="size-3.5" />
            </Button>
          </div>
        </div>
      )}
    </div>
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
