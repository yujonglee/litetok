import { ChartContainer, ChartTooltip, ChartTooltipContent, type ChartConfig } from '@litetok/ui/components/chart';
import { Bar, BarChart, CartesianGrid, Line, LineChart, XAxis, YAxis } from 'recharts';

type Row = Readonly<Record<string, string | number>>;

export type PlotDensity = 'compact' | 'comfortable';

function formatCompactValue(value: number, fallback: (value: number) => string) {
  const abs = Math.abs(value);
  if (abs >= 1_000_000) return `${Number((value / 1_000_000).toFixed(1))}M`;
  if (abs >= 1_000) return `${Number((value / 1_000).toFixed(1))}k`;
  return fallback(value);
}

function truncateLabel(value: string, maxChars: number) {
  return value.length > maxChars ? `${value.slice(0, maxChars - 1)}…` : value;
}

export type LinePlotProps = {
  config: ChartConfig;
  data: readonly Row[];
  keys: readonly string[];
  scale?: 'linear' | 'log';
  ticks?: readonly number[];
  formatValue: (value: number) => string;
  density?: PlotDensity;
};

export function LinePlot({
  config,
  data,
  keys,
  scale = 'linear',
  ticks,
  formatValue,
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
          tickFormatter={compact ? (value) => formatCompactValue(Number(value), formatValue) : formatValue}
          tick={tick}
          allowDataOverflow={scale === 'log'}
        />
        <ChartTooltip content={<ChartTooltipContent indicator="line" />} />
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
  scale: 'linear' | 'log';
  ticks?: readonly number[];
  formatValue: (value: number) => string;
  density?: PlotDensity;
};

export function BarPlot({ config, data, scale, ticks, formatValue, density = 'comfortable' }: BarPlotProps) {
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
          tickFormatter={compact ? (value) => formatCompactValue(Number(value), formatValue) : formatValue}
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
        <ChartTooltip cursor={false} content={<ChartTooltipContent />} />
        <Bar dataKey="value" radius={3} barSize={compact ? 14 : 16} isAnimationActive={false} />
      </BarChart>
    </ChartContainer>
  );
}
