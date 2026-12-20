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
        <span className="ml-auto font-mono text-[11px] text-muted-foreground sm:text-xs">{display.unit}</span>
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
              formatValue={formatValue}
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

function powersOfTen(values: readonly number[]): readonly number[] {
  const low = Math.floor(Math.log10(Math.min(...values)));
  const high = Math.ceil(Math.log10(Math.max(...values)));
  return Array.from({ length: high - low + 1 }, (_, step) => 10 ** (low + step));
}

export function BarChartOutput({ display }: { display: BarChartDisplay }) {
  const mounted = useIsClient();
  const compact = useMediaQuery('(max-width: 639px)', { initializeWithValue: false });
  const { ref, visible } = useVisibleOnce();
  const groups = [...new Set(display.bars.map((bar) => bar.group))];
  const data = display.bars.map((bar) => ({ ...bar, fill: color(groups.indexOf(bar.group)) }));
  const config: ChartConfig = { value: { label: display.unit } };
  const ticks = display.scale === 'log' ? powersOfTen(display.bars.map((bar) => bar.value)) : undefined;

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
        <span className="ml-auto font-mono text-[11px] text-muted-foreground sm:text-xs">{display.unit}</span>
      </div>
      <div ref={ref} className="my-3 sm:my-4" style={{ height: display.bars.length * 28 + 40 }}>
        <Suspense>
          {mounted && visible && (
            <BarPlot
              config={config}
              data={data}
              scale={display.scale ?? 'linear'}
              ticks={ticks}
              formatValue={formatValue}
              density={compact ? 'compact' : 'comfortable'}
            />
          )}
        </Suspense>
      </div>
    </figure>
  );
}
