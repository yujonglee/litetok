import type { BarChart as BarChartDisplay, LineChart as LineChartDisplay } from '@litetok/notebook-core';
import { number } from '@litetok/notebook-core/format';
import type { ChartConfig } from '@litetok/ui/components/chart';
import { lazy, Suspense, useEffect, useRef, useState } from 'react';
import { useIsClient, useMediaQuery } from 'usehooks-ts';
import { TableOutput } from './table-output.tsx';

const LinePlot = lazy(() => import('./chart-plots.tsx').then((module) => ({ default: module.LinePlot })));
const BarPlot = lazy(() => import('./chart-plots.tsx').then((module) => ({ default: module.BarPlot })));

function useVisibleOnce() {
  const ref = useRef<HTMLDivElement>(null);
  const [visible, setVisible] = useState(false);

  useEffect(() => {
    if (visible) return;
    const node = ref.current;
    if (!node || typeof IntersectionObserver === 'undefined') {
      setVisible(true);
      return;
    }
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) {
          setVisible(true);
          observer.disconnect();
        }
      },
      { rootMargin: '200px' },
    );
    observer.observe(node);
    return () => observer.disconnect();
  }, [visible]);

  return { ref, visible };
}

const color = (index: number) => `var(--chart-${(index % 5) + 1})`;
const formatValue = (value: number) => number(value, 2);
const legend = 'inline-flex items-center gap-1.5 font-mono text-[11px] text-muted-foreground sm:text-xs';

const LOG_LADDERS: readonly (readonly number[])[] = [[1, 2, 5], [1, 3], [1]];

function formatTick(value: number): string {
  const abs = Math.abs(value);
  if (abs > 0 && abs < 0.01) {
    const digits = Math.min(6, Math.ceil(-Math.log10(abs)));
    return number(value, digits);
  }
  return formatValue(value);
}

function logLadder(min: number, max: number, multipliers: readonly number[]): readonly number[] {
  const lowExp = Math.floor(Math.log10(min));
  const highExp = Math.ceil(Math.log10(max));
  const candidates: number[] = [];
  for (let exp = lowExp - 1; exp <= highExp + 1; exp++) {
    const base = 10 ** exp;
    for (const multiplier of multipliers) {
      candidates.push(Number((multiplier * base).toPrecision(12)));
    }
  }
  let start = 0;
  for (let i = 0; i < candidates.length; i++) {
    const candidate = candidates[i];
    if (candidate !== undefined && candidate <= min) start = i;
    else break;
  }
  let end = candidates.length - 1;
  for (let i = start; i < candidates.length; i++) {
    const candidate = candidates[i];
    if (candidate !== undefined && candidate >= max) {
      end = i;
      break;
    }
  }
  return candidates.slice(start, end + 1);
}

function logTicks(values: readonly number[], maxTicks: number): readonly number[] | undefined {
  if (values.length === 0) return undefined;
  let min = Infinity;
  let max = -Infinity;
  for (const value of values) {
    if (!Number.isFinite(value) || value <= 0) return undefined;
    if (value < min) min = value;
    if (value > max) max = value;
  }
  if (min === max) {
    const exp = Math.floor(Math.log10(min));
    return [Number((10 ** exp).toPrecision(12)), Number((10 ** (exp + 1)).toPrecision(12))];
  }
  for (const ladder of LOG_LADDERS) {
    const ticks = logLadder(min, max, ladder);
    if (ticks.length <= maxTicks) return ticks;
  }
  return logLadder(min, max, [1]);
}

export function LineChartOutput({ display }: { display: LineChartDisplay }) {
  const mounted = useIsClient();
  const compact = useMediaQuery('(max-width: 639px)', { initializeWithValue: false });
  const { ref, visible } = useVisibleOnce();
  const [hidden, setHidden] = useState<ReadonlySet<string>>(new Set());
  const keys = display.series.map((_, index) => `series${index}`);
  const config: ChartConfig = Object.fromEntries(
    display.series.map((series, index) => [keys[index], { label: series.name, color: color(index) }]),
  );
  const data = display.labels.map((label, at) => ({
    label,
    ...Object.fromEntries(display.series.map((series, index) => [keys[index], series.values[at]])),
  }));
  const visibleValues = display.series
    .filter((series) => !hidden.has(series.name))
    .flatMap((series) => series.values);
  const ticks = display.scale === 'log' ? logTicks(visibleValues, compact ? 6 : 8) : undefined;
  const scale = ticks ? 'log' : 'linear';
  const unitLabel = scale === 'log' ? `${display.unit} · log` : display.unit;
  const toggle = (name: string) =>
    setHidden(
      (current) => new Set(current.has(name) ? [...current].filter((other) => other !== name) : [...current, name]),
    );

  return (
    <figure data-slot="chart-output" className="m-0 min-w-0">
      <figcaption className="sr-only">{display.title}</figcaption>
      <fieldset className="flex flex-wrap items-center gap-x-3 gap-y-1.5 sm:gap-x-4 sm:gap-y-2">
        <legend className="sr-only">Series for {display.title}</legend>
        {display.series.map((series, index) => (
          <label key={series.name} className={`${legend} cursor-pointer`}>
            <input
              type="checkbox"
              checked={!hidden.has(series.name)}
              onChange={() => toggle(series.name)}
              style={{ accentColor: color(index) }}
            />
            {series.name}
          </label>
        ))}
        <span className="ml-auto font-mono text-[11px] text-muted-foreground sm:text-xs">{unitLabel}</span>
      </fieldset>
      <div ref={ref} className="my-3 h-52 sm:my-4 sm:h-64">
        <Suspense>
          {mounted && visible && (
            <LinePlot
              config={config}
              data={data}
              keys={keys.filter((_, index) => {
                const series = display.series[index];
                return series !== undefined && !hidden.has(series.name);
              })}
              scale={scale}
              ticks={ticks}
              formatValue={formatTick}
              density={compact ? 'compact' : 'comfortable'}
            />
          )}
        </Suspense>
      </div>
      <TableOutput
        display={{
          type: 'table',
          caption: `Exact values in ${display.unit}`,
          columns: ['series', ...display.labels],
          rows: display.series.map((series) => [series.name, ...series.values.map(formatValue)]),
          collapsed: true,
        }}
      />
    </figure>
  );
}

function powersOfTen(values: readonly number[]): readonly number[] | undefined {
  if (values.length === 0 || values.some((value) => !Number.isFinite(value) || value <= 0)) return undefined;
  const low = Math.floor(Math.log10(Math.min(...values)));
  const high = Math.ceil(Math.log10(Math.max(...values)));
  return Array.from({ length: high - low + 1 }, (_, step) => Number((10 ** (low + step)).toPrecision(12)));
}

export function BarChartOutput({ display }: { display: BarChartDisplay }) {
  const mounted = useIsClient();
  const compact = useMediaQuery('(max-width: 639px)', { initializeWithValue: false });
  const { ref, visible } = useVisibleOnce();
  const groups = [...new Set(display.bars.map((bar) => bar.group))];
  const data = display.bars.map((bar) => ({ ...bar, fill: color(groups.indexOf(bar.group)) }));
  const config: ChartConfig = { value: { label: display.unit } };
  const ticks = display.scale === 'log' ? powersOfTen(display.bars.map((bar) => bar.value)) : undefined;
  const scale = ticks ? 'log' : 'linear';
  const unitLabel = scale === 'log' ? `${display.unit} · log` : display.unit;

  return (
    <figure data-slot="chart-output" className="m-0 min-w-0">
      <figcaption className="sr-only">{display.title}</figcaption>
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5 sm:gap-x-4 sm:gap-y-2">
        {groups.map((group, index) => (
          <span key={group} className={legend}>
            <span aria-hidden="true" className="size-2.5 rounded-[2px]" style={{ backgroundColor: color(index) }} />
            {group}
          </span>
        ))}
        <span className="ml-auto font-mono text-[11px] text-muted-foreground sm:text-xs">{unitLabel}</span>
      </div>
      <div ref={ref} className="my-3 sm:my-4" style={{ height: display.bars.length * 28 + 40 }}>
        <Suspense>
          {mounted && visible && (
            <BarPlot
              config={config}
              data={data}
              scale={scale}
              ticks={ticks}
              formatValue={formatTick}
              density={compact ? 'compact' : 'comfortable'}
            />
          )}
        </Suspense>
      </div>
    </figure>
  );
}
