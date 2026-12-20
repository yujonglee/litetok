import { ChartContainer, ChartTooltip, ChartTooltipContent, type ChartConfig } from '@litetok/ui/components/chart';
import { Bar, BarChart, CartesianGrid, Line, LineChart, XAxis, YAxis } from 'recharts';

type Row = Readonly<Record<string, string | number>>;

export type LinePlotProps = {
  config: ChartConfig;
  data: readonly Row[];
  keys: readonly string[];
  formatValue: (value: number) => string;
};

export function LinePlot({ config, data, keys, formatValue }: LinePlotProps) {
  return (
    <ChartContainer config={config} className="aspect-auto h-full w-full font-mono">
      <LineChart data={[...data]} accessibilityLayer margin={{ top: 8, right: 8, bottom: 0, left: 0 }}>
        <CartesianGrid vertical={false} />
        <XAxis dataKey="label" tickLine={false} axisLine={false} tickMargin={8} padding={{ left: 32, right: 32 }} />
        <YAxis
          width="auto"
          tickLine={false}
          axisLine={false}
          tickMargin={8}
          tickCount={6}
          tickFormatter={formatValue}
        />
        <ChartTooltip content={<ChartTooltipContent indicator="line" />} />
        {keys.map((key) => (
          <Line
            key={key}
            dataKey={key}
            stroke={`var(--color-${key})`}
            strokeWidth={2.5}
            dot={{ r: 4, fill: `var(--color-${key})` }}
            activeDot={{ r: 6 }}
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
};

export function BarPlot({ config, data, scale, ticks, formatValue }: BarPlotProps) {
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
        margin={{ top: 0, right: 16, bottom: 0, left: 0 }}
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
          tickMargin={8}
          tickFormatter={formatValue}
          allowDataOverflow
        />
        <YAxis type="category" dataKey="label" width="auto" tickLine={false} axisLine={false} tickMargin={8} />
        <ChartTooltip cursor={false} content={<ChartTooltipContent />} />
        <Bar dataKey="value" radius={3} barSize={16} isAnimationActive={false} />
      </BarChart>
    </ChartContainer>
  );
}
