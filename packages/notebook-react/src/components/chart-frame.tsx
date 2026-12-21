import type { ChartScale } from '@litetok/notebook-core';
import { cn } from '@litetok/ui/lib/utils';
import type { ReactNode } from 'react';

export interface ChartLegendItem {
  readonly name: string;
  readonly color: string;
  readonly active?: boolean;
  readonly onToggle?: () => void;
}

export interface ChartFrameProps {
  readonly title: string;
  readonly unit: string;
  readonly items: readonly ChartLegendItem[];
  readonly scale?: ChartScale;
  readonly canToggleScale?: boolean;
  readonly onScaleChange?: (scale: ChartScale) => void;
  readonly children: ReactNode;
  readonly footer?: ReactNode;
  readonly className?: string;
}

const legendItemClass = 'inline-flex items-center gap-1.5 font-mono text-[11px] text-muted-foreground sm:text-xs';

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
}: ChartFrameProps) {
  const interactive = items.some((item) => item.onToggle !== undefined);
  const showToggle = canToggleScale && onScaleChange !== undefined;

  const scaleControls = (
    <div className="ml-auto flex items-center gap-2 font-mono text-[11px] text-muted-foreground sm:text-xs">
      {showToggle && (
        <div
          role="group"
          aria-label={`Scale for ${title}`}
          className="inline-flex overflow-hidden rounded border border-border [[data-export=static]_&]:hidden"
        >
          {(['linear', 'log'] as const).map((option) => (
            <button
              key={option}
              type="button"
              aria-pressed={scale === option}
              onClick={() => onScaleChange(option)}
              className={cn(
                'cursor-pointer px-1.5 py-0.5 text-[10px] leading-tight transition-colors',
                scale === option
                  ? 'bg-muted font-medium text-foreground'
                  : 'text-muted-foreground hover:text-foreground',
              )}
            >
              {option === 'linear' ? 'lin' : 'log'}
            </button>
          ))}
        </div>
      )}
      <span className={showToggle ? '[[data-export=static]_&]:hidden' : undefined}>{unit}</span>
      {showToggle && (
        <span className="hidden [[data-export=static]_&]:inline">{scale === 'log' ? `${unit} · log` : unit}</span>
      )}
    </div>
  );

  return (
    <figure data-slot="chart-output" className={cn('m-0 min-w-0', className)}>
      <figcaption className="sr-only">{title}</figcaption>
      {interactive ? (
        <fieldset className="flex flex-wrap items-center gap-x-3 gap-y-1.5 sm:gap-x-4 sm:gap-y-2">
          <legend className="sr-only">Series for {title}</legend>
          {items.map((item) => (
            <label
              key={item.name}
              className={cn(
                legendItemClass,
                'cursor-pointer',
                item.active === false && '[[data-export=static]_&]:hidden',
              )}
            >
              <input
                type="checkbox"
                checked={item.active !== false}
                onChange={item.onToggle}
                className="[[data-export=static]_&]:hidden"
                style={{ accentColor: item.color }}
              />
              <span
                aria-hidden="true"
                className="hidden size-2.5 rounded-[2px] [[data-export=static]_&]:inline-block"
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
