import type {
  BarChart as BarChartDisplay,
  ChartScale,
  LineChart as LineChartDisplay,
} from '@stopdividingbyfour/notebook-core';
import type { ChartConfig } from '@stopdividingbyfour/ui/components/chart';
import { lazy, Suspense, useEffect, useRef, useState } from 'react';
import { useIsClient, useMediaQuery } from 'usehooks-ts';
import { ChartFrame } from './chart-frame.tsx';
import { canUseLogScale, chartColor, formatChartValue, formatTickValue, resolveAxisScale } from './chart-scale.ts';
import { TableOutput } from './table-output.tsx';

const LinePlot = lazy(() => import('./chart-plots.tsx').then((module) => ({ default: module.LinePlot })));
const BarPlot = lazy(() => import('./chart-plots.tsx').then((module) => ({ default: module.BarPlot })));

function ChartPlaceholder() {
  return (
    <div
      data-slot="chart-placeholder"
      aria-hidden="true"
      className="h-full w-full rounded-lg bg-muted/60 motion-safe:animate-pulse"
    />
  );
}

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

export function LineChartOutput({ display }: { display: LineChartDisplay }) {
  const mounted = useIsClient();
  const compact = useMediaQuery('(max-width: 639px)', { initializeWithValue: false });
  const { ref, visible } = useVisibleOnce();
  const [hidden, setHidden] = useState<ReadonlySet<string>>(new Set());
  const [requestedScale, setRequestedScale] = useState<ChartScale>(display.scale ?? 'linear');
  useEffect(() => {
    setRequestedScale(display.scale ?? 'linear');
  }, [display]);

  const keys = display.series.map((_, index) => `series${index}`);
  const config: ChartConfig = Object.fromEntries(
    display.series.map((series, index) => [keys[index], { label: series.name, color: chartColor(index) }]),
  );
  const data = display.labels.map((label, at) => ({
    label,
    ...Object.fromEntries(display.series.map((series, index) => [keys[index], series.values[at]])),
  }));
  const visibleValues = display.series.filter((series) => !hidden.has(series.name)).flatMap((series) => series.values);
  const { scale, ticks } = resolveAxisScale(requestedScale, visibleValues, {
    kind: 'line',
    maxTicks: compact ? 6 : 8,
  });
  const toggle = (name: string) =>
    setHidden(
      (current) => new Set(current.has(name) ? [...current].filter((other) => other !== name) : [...current, name]),
    );

  return (
    <ChartFrame
      title={display.title}
      unit={display.unit}
      scale={scale}
      canToggleScale={canUseLogScale(visibleValues)}
      onScaleChange={setRequestedScale}
      items={display.series.map((series, index) => ({
        name: series.name,
        color: chartColor(index),
        active: !hidden.has(series.name),
        onToggle: () => toggle(series.name),
      }))}
      footer={
        <TableOutput
          display={{
            type: 'table',
            caption: `Exact values in ${display.unit}`,
            columns: ['series', ...display.labels],
            rows: display.series.map((series) => [series.name, ...series.values.map(formatChartValue)]),
            collapsed: true,
          }}
        />
      }
    >
      <div ref={ref} className="my-3 h-52 sm:my-4 sm:h-64">
        {mounted && visible ? (
          <Suspense fallback={<ChartPlaceholder />}>
            <LinePlot
              config={config}
              data={data}
              keys={keys.filter((_, index) => {
                const series = display.series[index];
                return series !== undefined && !hidden.has(series.name);
              })}
              scale={scale}
              ticks={ticks}
              unit={display.unit}
              formatValue={formatTickValue}
              density={compact ? 'compact' : 'comfortable'}
            />
          </Suspense>
        ) : (
          <ChartPlaceholder />
        )}
      </div>
    </ChartFrame>
  );
}

export function BarChartOutput({ display }: { display: BarChartDisplay }) {
  const mounted = useIsClient();
  const compact = useMediaQuery('(max-width: 639px)', { initializeWithValue: false });
  const { ref, visible } = useVisibleOnce();
  const [requestedScale, setRequestedScale] = useState<ChartScale>(display.scale ?? 'linear');
  useEffect(() => {
    setRequestedScale(display.scale ?? 'linear');
  }, [display]);

  const groups = [...new Set(display.bars.map((bar) => bar.group))];
  const data = display.bars.map((bar) => ({ ...bar, fill: chartColor(groups.indexOf(bar.group)) }));
  const config: ChartConfig = { value: { label: display.unit } };
  const values = display.bars.map((bar) => bar.value);
  const { scale, ticks } = resolveAxisScale(requestedScale, values, { kind: 'bar' });

  return (
    <ChartFrame
      title={display.title}
      unit={display.unit}
      scale={scale}
      canToggleScale={canUseLogScale(values)}
      onScaleChange={setRequestedScale}
      items={groups.map((group, index) => ({
        name: group,
        color: chartColor(index),
      }))}
    >
      <div ref={ref} className="my-3 sm:my-4" style={{ height: display.bars.length * 28 + 40 }}>
        {mounted && visible ? (
          <Suspense fallback={<ChartPlaceholder />}>
            <BarPlot
              config={config}
              data={data}
              scale={scale}
              ticks={ticks}
              unit={display.unit}
              formatValue={formatTickValue}
              density={compact ? 'compact' : 'comfortable'}
            />
          </Suspense>
        ) : (
          <ChartPlaceholder />
        )}
      </div>
    </ChartFrame>
  );
}
