import type { ChartScale } from '@stopdividingbyfour/notebook-core';
import {
  ChartContainer,
  ChartTooltip,
  ChartTooltipContent,
  type ChartConfig,
} from '@stopdividingbyfour/ui/components/chart';
import { Bar, BarChart, CartesianGrid, Line, LineChart, XAxis, YAxis } from 'recharts';
import { formatCompactTick, formatTooltipValue } from './chart-scale.ts';

type Row = Readonly<Record<string, string | number>>;

export type PlotDensity = 'compact' | 'comfortable';

function truncateLabel(value: string, maxChars: number) {
  return value.length > maxChars ? `${value.slice(0, maxChars - 1)}…` : value;
}

function tooltipFormatter(config: ChartConfig, formatValue: (value: number) => string, unit?: string) {
  return (value: unknown, name: unknown, item: { dataKey?: unknown; color?: string; payload?: { fill?: string } }) => {
    const key = String(item.dataKey ?? name ?? 'value');
    const entry = config[key];
    const indicatorColor = item.payload?.fill ?? item.color;
    const formatted = typeof value === 'number' ? formatValue(value) : String(value);
    const label = entry?.label ?? String(name ?? key);
    return (
      <div className="flex w-full items-center justify-between gap-4 leading-none">
        <span className="inline-flex items-center gap-1.5 text-muted-foreground">
          {indicatorColor && (
            <span
              aria-hidden="true"
              className="size-2 shrink-0 rounded-[2px]"
              style={{ backgroundColor: indicatorColor }}
            />
          )}
          {label}
        </span>
        <span className="font-mono font-medium text-foreground tabular-nums">
          {unit ? `${formatted} ${unit}` : formatted}
        </span>
      </div>
    );
  };
}

export type LinePlotProps = {
  config: ChartConfig;
  data: readonly Row[];
  keys: readonly string[];
  scale?: ChartScale;
  ticks?: readonly number[];
  unit?: string;
  formatValue: (value: number) => string;
  formatTooltip?: (value: number) => string;
  density?: PlotDensity;
};

export function LinePlot({
  config,
  data,
  keys,
  scale = 'linear',
  ticks,
  unit,
  formatValue,
  formatTooltip = formatTooltipValue,
  density = 'comfortable',
}: LinePlotProps) {
  const compact = density === 'compact';
  const tick = compact ? { fontSize: 11 } : undefined;
  const firstTick = ticks?.[0];
  const lastTick = ticks?.[ticks.length - 1];
  const domain: [number, number | 'auto'] | undefined =
    firstTick !== undefined && lastTick !== undefined ? [firstTick, lastTick] : undefined;
  return (
    <ChartContainer config={config} className="aspect-auto h-full w-full font-mono">
      <LineChart data={[...data]} accessibilityLayer margin={{ top: 8, right: compact ? 16 : 24, bottom: 0, left: 0 }}>
        <CartesianGrid vertical={false} />
        <XAxis
          dataKey="label"
          tickLine={false}
          axisLine={false}
          tickMargin={compact ? 6 : 8}
          padding={compact ? { left: 14, right: 14 } : { left: 32, right: 32 }}
          interval={compact ? 'preserveStartEnd' : undefined}
          minTickGap={compact ? 16 : undefined}
          tick={tick}
        />
        <YAxis
          width="auto"
          scale={scale}
          domain={domain}
          ticks={ticks ? [...ticks] : undefined}
          tickLine={false}
          axisLine={false}
          tickMargin={compact ? 4 : 8}
          tickCount={ticks ? undefined : compact ? 5 : 6}
          tickFormatter={compact ? (value) => formatCompactTick(Number(value), formatValue) : formatValue}
          tick={tick}
          allowDataOverflow={scale === 'log'}
        />
        <ChartTooltip content={<ChartTooltipContent formatter={tooltipFormatter(config, formatTooltip, unit)} />} />
        {keys.map((key) => (
          <Line
            key={key}
            dataKey={key}
            stroke={`var(--color-${key})`}
            strokeWidth={compact ? 2 : 2.5}
            dot={{ r: compact ? 3 : 4, fill: `var(--color-${key})` }}
            activeDot={{ r: compact ? 5 : 6 }}
            isAnimationActive={false}
          />
        ))}
      </LineChart>
    </ChartContainer>
  );
}

export type BarPlotProps = {
  config: ChartConfig;
  data: readonly Row[];
  scale: ChartScale;
  ticks?: readonly number[];
  unit?: string;
  formatValue: (value: number) => string;
  formatTooltip?: (value: number) => string;
  density?: PlotDensity;
};

export function BarPlot({
  config,
  data,
  scale,
  ticks,
  unit,
  formatValue,
  formatTooltip = formatTooltipValue,
  density = 'comfortable',
}: BarPlotProps) {
  const compact = density === 'compact';
  const tick = compact ? { fontSize: 11 } : undefined;
  const firstTick = ticks?.[0];
  const lastTick = ticks?.[ticks.length - 1];
  const domain: [number, number | 'auto'] =
    firstTick !== undefined && lastTick !== undefined ? [firstTick, lastTick] : [0, 'auto'];
  return (
    <ChartContainer config={config} className="aspect-auto h-full w-full font-mono">
      <BarChart
        data={[...data]}
        layout="vertical"
        accessibilityLayer
        margin={{ top: 0, right: compact ? 20 : 36, bottom: 0, left: 0 }}
      >
        <CartesianGrid horizontal={false} />
        <XAxis
          type="number"
          dataKey="value"
          scale={scale}
          domain={domain}
          ticks={ticks ? [...ticks] : undefined}
          tickLine={false}
          axisLine={false}
          tickMargin={compact ? 6 : 8}
          minTickGap={compact ? 24 : undefined}
          interval={compact ? 'preserveStartEnd' : undefined}
          tickFormatter={compact ? (value) => formatCompactTick(Number(value), formatValue) : formatValue}
          tick={tick}
          allowDataOverflow
        />
        <YAxis
          type="category"
          dataKey="label"
          width={compact ? 142 : 'auto'}
          tickLine={false}
          axisLine={false}
          tickMargin={compact ? 6 : 8}
          tickFormatter={compact ? (value) => truncateLabel(String(value), 18) : undefined}
          tick={tick}
        />
        <ChartTooltip
          cursor={false}
          content={<ChartTooltipContent formatter={tooltipFormatter(config, formatTooltip, unit)} />}
        />
        <Bar dataKey="value" radius={3} barSize={compact ? 14 : 16} isAnimationActive={false} />
      </BarChart>
    </ChartContainer>
  );
}
