import type { ChartScale } from '@stopdividingbyfour/notebook-core';
import { number } from '@stopdividingbyfour/notebook-core/format';

const LOG_LADDERS: readonly (readonly number[])[] = [[1, 2, 5], [1, 3], [1]];

export const chartColor = (index: number) => `var(--chart-${(index % 5) + 1})`;

export const formatChartValue = (value: number) => number(value, 2);

export function formatTickValue(value: number): string {
  const abs = Math.abs(value);
  if (abs > 0 && abs < 0.01) {
    const digits = Math.min(6, Math.ceil(-Math.log10(abs)));
    return number(value, digits);
  }
  return formatChartValue(value);
}

export function formatTooltipValue(value: number): string {
  const abs = Math.abs(value);
  if (abs > 0 && abs < 1) {
    const digits = Math.min(6, Math.max(3, Math.ceil(-Math.log10(abs)) + 1));
    return number(value, digits);
  }
  return formatChartValue(value);
}

export function formatCompactTick(value: number, fallback: (value: number) => string): string {
  const abs = Math.abs(value);
  if (abs >= 1_000_000) return `${Number((value / 1_000_000).toFixed(1))}M`;
  if (abs >= 1_000) return `${Number((value / 1_000).toFixed(1))}k`;
  return fallback(value);
}

export function canUseLogScale(values: readonly number[]): boolean {
  return values.length > 0 && values.every((value) => Number.isFinite(value) && value > 0);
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

export function computeLogTicks(values: readonly number[], maxTicks: number): readonly number[] | undefined {
  if (!canUseLogScale(values)) return undefined;
  const min = Math.min(...values);
  const max = Math.max(...values);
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

export function computePowerTicks(values: readonly number[]): readonly number[] | undefined {
  if (!canUseLogScale(values)) return undefined;
  const low = Math.floor(Math.log10(Math.min(...values)));
  const high = Math.ceil(Math.log10(Math.max(...values)));
  return Array.from({ length: high - low + 1 }, (_, step) => Number((10 ** (low + step)).toPrecision(12)));
}

export interface ResolvedAxisScale {
  readonly scale: ChartScale;
  readonly ticks: readonly number[] | undefined;
}

export function resolveAxisScale(
  requested: ChartScale,
  values: readonly number[],
  options: { readonly kind: 'line' | 'bar'; readonly maxTicks?: number },
): ResolvedAxisScale {
  if (requested !== 'log') return { scale: 'linear', ticks: undefined };
  const ticks = options.kind === 'bar' ? computePowerTicks(values) : computeLogTicks(values, options.maxTicks ?? 8);
  return ticks ? { scale: 'log', ticks } : { scale: 'linear', ticks: undefined };
}
