import { Button } from '@stopdividingbyfour/ui/components/button';
import type { UseQueryResult } from '@tanstack/react-query';
import { RotateCw } from 'lucide-react';
import { useEffect, useState, type ReactNode } from 'react';

const SLOW_AFTER_MS = 2000;

function useSlow(pending: boolean): boolean {
  const [slow, setSlow] = useState(false);
  useEffect(() => {
    if (!pending) return;
    const timer = setTimeout(() => setSlow(true), SLOW_AFTER_MS);
    return () => {
      clearTimeout(timer);
      setSlow(false);
    };
  }, [pending]);
  return slow;
}

function formatError(estimate: number, exact: number): string {
  if (estimate === exact) return 'estimate matches';
  if (exact === 0) return '';
  const percent = (Math.abs(estimate - exact) / exact) * 100;
  return `estimate is ${percent < 0.1 ? '<0.1' : percent.toFixed(1)}% ${estimate > exact ? 'over' : 'under'}`;
}

function Count({ label, value, note }: { label: string; value: ReactNode; note: ReactNode }) {
  return (
    <div className="flex min-w-0 flex-col gap-0.5 px-3 py-2">
      <dt className="text-[11px] font-medium text-muted-foreground">{label}</dt>
      <dd className="flex h-7 items-center font-mono text-lg font-medium text-foreground tabular-nums">{value}</dd>
      <dd className="flex h-5 items-center text-[11px] text-muted-foreground">{note}</dd>
    </div>
  );
}

/** The estimate is instant. The exact count may wait for a tokenizer to load, and never blocks sharing. */
export function ShareCounts({
  estimate,
  exact,
}: {
  estimate: number;
  exact: Pick<UseQueryResult<number | null>, 'data' | 'isPending' | 'isError' | 'error' | 'refetch'>;
}) {
  const slow = useSlow(exact.isPending);

  let value: ReactNode;
  let note: ReactNode;
  if (exact.isPending) {
    value = <span aria-hidden="true" className="h-4 w-20 animate-pulse rounded bg-muted motion-reduce:animate-none" />;
    note = slow ? 'Starting the tokenizer…' : 'Counting…';
  } else if (exact.isError) {
    value = '—';
    note = (
      <>
        <span className="truncate">{exact.error?.message}</span>
        <Button
          type="button"
          variant="ghost"
          size="xs"
          onClick={() => void exact.refetch()}
          className="ml-1 h-5 px-1.5"
        >
          <RotateCw aria-hidden="true" className="size-3" />
          Retry
        </Button>
      </>
    );
  } else if (exact.data === null || exact.data === undefined) {
    value = '—';
    note = 'No public tokenizer';
  } else {
    value = exact.data.toLocaleString('en-US');
    note = formatError(estimate, exact.data);
  }

  return (
    <dl
      data-slot="share-counts"
      className="grid grid-cols-2 divide-x divide-border overflow-hidden rounded-xl border border-border bg-card"
    >
      <Count label="Estimate" value={`~${estimate.toLocaleString('en-US')}`} note="Instant, in your browser" />
      <div aria-live="polite" aria-busy={exact.isPending} className="min-w-0">
        <Count label="Exact" value={value} note={note} />
      </div>
    </dl>
  );
}
