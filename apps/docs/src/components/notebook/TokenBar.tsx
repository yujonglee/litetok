import { number } from '@stopdividingbyfour/notebook-core/format';
import { type ReactNode, useId } from 'react';

export function Choice<T extends string | number>({
  label,
  options,
  value,
  onChange,
}: {
  label: string;
  options: readonly T[];
  value: T;
  onChange: (value: T) => void;
}) {
  const name = useId();
  return (
    <fieldset className="flex items-center gap-1 text-xs font-medium">
      <legend className="sr-only">{label}</legend>
      <span aria-hidden="true" className="mr-1">
        {label}
      </span>
      {options.map((option) => (
        <label
          key={option}
          className="min-w-8 cursor-pointer rounded-md px-2 py-1.5 text-center text-muted-foreground hover:bg-muted has-checked:bg-primary has-checked:text-primary-foreground has-focus-visible:ring-2 has-focus-visible:ring-ring"
        >
          <input
            type="radio"
            name={name}
            className="sr-only"
            checked={value === option}
            onChange={() => onChange(option)}
          />
          {option}
        </label>
      ))}
    </fieldset>
  );
}

export function TokenLegend({ primary, extra }: { primary: string; extra: string }) {
  return (
    <div className="flex flex-wrap items-center gap-2 font-medium">
      <span className="flex items-center gap-1.5">
        <span className="size-2.5 rounded-sm bg-primary" /> {primary}
      </span>
      +
      <span className="flex items-center gap-1.5">
        <span className="size-2.5 rounded-sm bg-chart-3" /> {extra}
      </span>
      = Input tokens
    </div>
  );
}

export function TokenBar({
  children,
  maximum,
  primary,
  extra,
}: {
  children: ReactNode;
  maximum: number;
  primary: number;
  extra?: number;
}) {
  return (
    <div className="grid grid-cols-[1fr_auto] items-center gap-x-3 gap-y-1.5 @2xl:grid-cols-[14rem_1fr_11rem]">
      <div>{children}</div>
      <div
        aria-hidden="true"
        className="col-span-2 row-start-2 flex h-4 overflow-hidden rounded-sm bg-muted/60 @2xl:col-span-1 @2xl:row-auto"
      >
        <span className="bg-primary" style={{ width: `${(100 * primary) / maximum}%` }} />
        {extra !== undefined && <span className="bg-chart-3" style={{ width: `${(100 * extra) / maximum}%` }} />}
      </div>
      <div className="text-right font-mono">
        {extra !== undefined && (
          <>
            <span className="text-primary">{number(primary)}</span>
            {' + '}
            <span className="text-chart-3">{number(extra)}</span>
            {' = '}
          </>
        )}
        <strong className="inline-block min-w-[3ch] text-sm">{number(primary + (extra ?? 0))}</strong>
        <span className="sr-only"> input tokens</span>
      </div>
    </div>
  );
}
