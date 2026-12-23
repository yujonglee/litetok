import { cn } from '@stopdividingbyfour/ui/lib/utils';

type ComparisonBarProps = {
  label: string;
  value: string;
  fraction: number;
  tone: 'exact' | 'baseline' | 'estimate';
  reference?: number;
  detail?: string;
};

export function ComparisonBar({ label, value, fraction, tone, reference, detail }: ComparisonBarProps) {
  return (
    <div
      className={cn(
        'space-y-2 font-medium tabular-nums',
        tone === 'baseline' && 'text-chart-3',
        tone === 'estimate' && 'text-primary',
      )}
    >
      <div className="flex flex-wrap items-baseline justify-between gap-x-2">
        <span className="text-sm">{label}</span>{' '}
        <strong className="font-heading text-xl font-semibold tracking-tight">{value}</strong>
      </div>
      <div aria-hidden="true" className="relative h-3.5 rounded-sm bg-muted">
        <div
          className={cn('h-full rounded-sm bg-current', tone === 'exact' && 'opacity-70')}
          style={{ width: `${fraction * 100}%` }}
        />
        {reference !== undefined && (
          <div
            className="absolute -inset-y-1 w-0.5 -translate-x-1/2 bg-foreground"
            style={{ left: `${reference * 100}%` }}
          />
        )}
      </div>
      {detail && <div className="text-sm">{detail}</div>}
    </div>
  );
}
