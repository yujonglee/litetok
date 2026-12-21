import type { ChartScale } from '@stopdividingbyfour/notebook-core';
import { focusRing } from '@stopdividingbyfour/ui/lib/styles';
import { cn, cva } from '@stopdividingbyfour/ui/lib/utils';
import type { ComponentProps, ReactNode } from 'react';

export interface ChartLegendItem {
  readonly name: string;
  readonly color: string;
  readonly active?: boolean;
  readonly onToggle?: () => void;
}

export interface ChartFrameProps extends Omit<ComponentProps<'figure'>, 'children' | 'title'> {
  readonly title: string;
  readonly unit: string;
  readonly items: readonly ChartLegendItem[];
  readonly scale?: ChartScale;
  readonly canToggleScale?: boolean;
  readonly onScaleChange?: (scale: ChartScale) => void;
  readonly children: ReactNode;
  readonly footer?: ReactNode;
}

const legendItemClass = 'inline-flex items-center gap-1.5 font-mono text-[11px] text-muted-foreground sm:text-xs';

const scaleButtonVariants = cva(
  [
    'cursor-pointer px-1.5 py-0.5 text-[10px] leading-tight transition-colors first:rounded-l-[3px] last:rounded-r-[3px] focus-visible:z-10',
    focusRing,
  ],
  {
    variants: {
      active: {
        true: 'bg-muted font-medium text-foreground',
        false: 'text-muted-foreground hover:text-foreground',
      },
    },
    defaultVariants: {
      active: false,
    },
  },
);

export function ChartFrame({
  title,
  unit,
  items,
  scale = 'linear',
  canToggleScale = false,
  onScaleChange,
  children,
  footer,
  className,
  ...props
}: ChartFrameProps) {
  const interactive = items.some((item) => item.onToggle !== undefined);
  const showToggle = canToggleScale && onScaleChange !== undefined;

  const scaleControls = (
    <div className="ml-auto flex items-center gap-2 font-mono text-[11px] text-muted-foreground sm:text-xs">
      {showToggle && (
        <div
          role="group"
          aria-label={`Scale for ${title}`}
          className="inline-flex rounded border border-border static-export:hidden"
        >
          {(['linear', 'log'] as const).map((option) => (
            <button
              key={option}
              type="button"
              aria-pressed={scale === option}
              onClick={() => onScaleChange(option)}
              className={scaleButtonVariants({ active: scale === option })}
            >
              {option === 'linear' ? 'lin' : 'log'}
            </button>
          ))}
        </div>
      )}
      <span className={showToggle ? 'static-export:hidden' : undefined}>{unit}</span>
      {showToggle && <span className="hidden static-export:inline">{scale === 'log' ? `${unit} · log` : unit}</span>}
    </div>
  );

  return (
    <figure data-slot="chart-output" className={cn('m-0 min-w-0', className)} {...props}>
      <figcaption className="sr-only">{title}</figcaption>
      {interactive ? (
        <fieldset className="flex flex-wrap items-center gap-x-3 gap-y-1.5 sm:gap-x-4 sm:gap-y-2">
          <legend className="sr-only">Series for {title}</legend>
          {items.map((item) => (
            <label
              key={item.name}
              className={cn(legendItemClass, 'cursor-pointer', item.active === false && 'static-export:hidden')}
            >
              <input
                type="checkbox"
                checked={item.active !== false}
                onChange={item.onToggle}
                className="static-export:hidden"
                style={{ accentColor: item.color }}
              />
              <span
                aria-hidden="true"
                className="hidden size-2.5 rounded-[2px] static-export:inline-block"
                style={{ backgroundColor: item.color }}
              />
              {item.name}
            </label>
          ))}
          {scaleControls}
        </fieldset>
      ) : (
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5 sm:gap-x-4 sm:gap-y-2">
          {items.map((item) => (
            <span key={item.name} className={legendItemClass}>
              <span aria-hidden="true" className="size-2.5 rounded-[2px]" style={{ backgroundColor: item.color }} />
              {item.name}
            </span>
          ))}
          {scaleControls}
        </div>
      )}
      {children}
      {footer}
    </figure>
  );
}
