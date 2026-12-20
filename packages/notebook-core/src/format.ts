export const number = (value: number, digits = 1) => value.toLocaleString('en-US', { maximumFractionDigits: digits });

// Exact binary thresholds for input labels, including fractional KiB.
export const byteLimit = (bytes: number) => (bytes < 1024 ? `${bytes} B` : `${bytes / 1024} KiB`);

export function fileSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KiB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MiB`;
}

// Input is always in nanoseconds.
export function duration(ns: number): string {
  if (ns < 1_000) return `${number(ns, 0)} ns`;
  if (ns < 1_000_000) return `${number(ns / 1_000, 2)} µs`;
  return `${number(ns / 1_000_000, 2)} ms`;
}

export type Formatter<T = number> = (value: T) => string;

// Composable formatters exported as `fmt` from 'notebook' for declarative cells.
export const fmt = {
  number:
    (digits = 1): Formatter =>
    (value) =>
      number(value, digits),
  fixed:
    (digits = 2): Formatter =>
    (value) =>
      value.toFixed(digits),
  percent:
    (digits = 2): Formatter =>
    (ratio) =>
      `${(100 * ratio).toFixed(digits)}%`,
  unit:
    (suffix: string, digits = 1): Formatter =>
    (value) =>
      `${number(value, digits)}${suffix === '%' ? '' : ' '}${suffix}`,
  byteLimit,
  fileSize,
  duration,
} as const;
