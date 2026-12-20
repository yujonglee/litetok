export interface Series {
  readonly name: string;
  readonly values: readonly number[];
}

export interface LineChart {
  readonly type: 'line-chart';
  readonly title: string;
  readonly unit: string;
  readonly labels: readonly string[];
  readonly series: readonly Series[];
}

export interface Bar {
  readonly label: string;
  readonly value: number;
  readonly group: string;
}

export interface BarChart {
  readonly type: 'bar-chart';
  readonly title: string;
  readonly unit: string;
  readonly scale?: 'linear' | 'log';
  readonly bars: readonly Bar[];
}

export type CellTone = 'primary' | 'subtle';
export type ToneResult = CellTone | false | null | undefined;
export type TableCell = string | { readonly text: string; readonly tone: CellTone };

export interface Table {
  readonly type: 'table';
  readonly caption: string;
  readonly columns: readonly string[];
  readonly rows: readonly (readonly TableCell[])[];
  readonly collapsed?: boolean;
}

export type Display = LineChart | BarChart | Table;

export type Accessor<T, V = unknown> = (keyof T & string) | ((row: T) => V);
export type SortOrder = 'asc' | 'desc';
export type SortSpec<T> =
  | Accessor<T, number | string>
  | { readonly by: Accessor<T, number | string>; readonly order?: SortOrder };

export type LineChartSpec<L = string> =
  | Omit<LineChart, 'type'>
  | {
      readonly title: string;
      readonly unit: string;
      readonly labels: readonly L[];
      readonly labelFormat: (label: L) => string;
      readonly series: readonly Series[];
    };

export type BarChartSpec<T = Record<string, unknown>> =
  | Omit<BarChart, 'type'>
  | {
      readonly title: string;
      readonly unit: string;
      readonly scale?: 'linear' | 'log';
      readonly data: readonly T[];
      readonly label: Accessor<T, string>;
      readonly value: Accessor<T, number>;
      readonly group?: Accessor<T, string>;
      readonly sort?: SortOrder | SortSpec<T>;
    };

export type TableCellInput =
  | TableCell
  | number
  | boolean
  | null
  | undefined
  | { readonly text: string | number | boolean | null | undefined; readonly tone?: ToneResult };

export interface MatrixTableSpec {
  readonly caption: string;
  readonly columns: readonly string[];
  readonly rows: readonly (readonly TableCellInput[])[];
  readonly collapsed?: boolean;
  readonly empty?: string;
}

export interface TableContext<T> {
  readonly rows: readonly T[];
  readonly index: number;
  readonly min: (accessor: Accessor<T, number | null | undefined>) => number;
  readonly max: (accessor: Accessor<T, number | null | undefined>) => number;
}

export interface ColumnObjectSpec<T> {
  readonly label?: string;
  readonly value: Accessor<T>;
  // Method syntax is bivariant under strictFunctionTypes so typed formatters like `fmt.number(2)`
  // and unannotated callbacks both assign cleanly without `any`.
  format?(value: unknown, row: T): string;
  readonly tone?: CellTone | ((row: T, ctx: TableContext<T>) => ToneResult);
  readonly empty?: string;
}

export type ColumnSpec<T> = (keyof T & string) | ColumnObjectSpec<T>;

export interface DataTableSpec<T> {
  readonly caption: string;
  readonly data: readonly T[];
  readonly columns: readonly ColumnSpec<T>[];
  readonly sortBy?: SortSpec<T>;
  readonly collapsed?: boolean;
  readonly empty?: string;
}

export type TableSpec<T = Record<string, unknown>> = MatrixTableSpec | DataTableSpec<T>;

const DEFAULT_EMPTY = '—';
const displays = new WeakSet<object>();

function declare<D extends Display>(display: D): D {
  displays.add(display);
  return display;
}

export function isDisplay(value: unknown): value is Display {
  return typeof value === 'object' && value !== null && displays.has(value);
}

function read<T, V>(row: T, accessor: Accessor<T, V>): V {
  return typeof accessor === 'function' ? accessor(row) : (row[accessor] as V);
}

function sortRows<T>(rows: readonly T[], spec: SortSpec<T> | undefined): readonly T[] {
  if (spec === undefined) return rows;
  const by = typeof spec === 'object' ? spec.by : spec;
  const factor = typeof spec === 'object' && spec.order === 'desc' ? -1 : 1;
  return [...rows].sort((a, b) => {
    const left = read(a, by);
    const right = read(b, by);
    if (typeof left === 'number' && typeof right === 'number') return (left - right) * factor;
    return String(left).localeCompare(String(right)) * factor;
  });
}

function toCell(input: TableCellInput, empty: string): TableCell {
  if (input === null || input === undefined) return empty;
  if (typeof input === 'object') {
    const text = input.text === null || input.text === undefined ? empty : String(input.text);
    return input.tone ? { text, tone: input.tone } : text;
  }
  return String(input);
}

function buildLineChart<L = string>(spec: LineChartSpec<L>): LineChart {
  const labels = 'labelFormat' in spec ? spec.labels.map(spec.labelFormat) : spec.labels;
  return declare({
    type: 'line-chart',
    title: spec.title,
    unit: spec.unit,
    labels,
    series: spec.series,
  });
}

function buildBarChart<T = Record<string, unknown>>(spec: BarChartSpec<T>): BarChart {
  if (!('data' in spec)) {
    return declare({ ...spec, type: 'bar-chart' });
  }
  const byValue = spec.sort === 'asc' || spec.sort === 'desc';
  const rows = byValue ? spec.data : sortRows(spec.data, spec.sort);
  const bars: Bar[] = rows.map((row) => ({
    label: String(read(row, spec.label)),
    value: Number(read(row, spec.value)),
    group: spec.group !== undefined ? String(read(row, spec.group)) : spec.unit,
  }));
  if (byValue) {
    const factor = spec.sort === 'desc' ? -1 : 1;
    bars.sort((a, b) => (a.value - b.value) * factor);
  }
  return declare({
    type: 'bar-chart',
    title: spec.title,
    unit: spec.unit,
    ...(spec.scale !== undefined ? { scale: spec.scale } : {}),
    bars,
  });
}

function numericValues<T>(rows: readonly T[], accessor: Accessor<T, number | null | undefined>): number[] {
  const values: number[] = [];
  for (const row of rows) {
    const raw = read(row, accessor);
    if (typeof raw === 'number' && Number.isFinite(raw)) values.push(raw);
  }
  return values;
}

function buildTable<T = Record<string, unknown>>(spec: TableSpec<T>): Table {
  const fallback = spec.empty ?? DEFAULT_EMPTY;
  if (!('data' in spec)) {
    return declare({
      type: 'table',
      caption: spec.caption,
      columns: spec.columns,
      rows: spec.rows.map((row) => row.map((cell) => toCell(cell, fallback))),
      ...(spec.collapsed !== undefined ? { collapsed: spec.collapsed } : {}),
    });
  }

  const rows = sortRows(spec.data, spec.sortBy);
  const mins = new Map<Accessor<T, number | null | undefined>, number>();
  const maxs = new Map<Accessor<T, number | null | undefined>, number>();
  const min = (accessor: Accessor<T, number | null | undefined>) => {
    let cached = mins.get(accessor);
    if (cached === undefined) {
      cached = Math.min(...numericValues(rows, accessor));
      mins.set(accessor, cached);
    }
    return cached;
  };
  const max = (accessor: Accessor<T, number | null | undefined>) => {
    let cached = maxs.get(accessor);
    if (cached === undefined) {
      cached = Math.max(...numericValues(rows, accessor));
      maxs.set(accessor, cached);
    }
    return cached;
  };

  const columns = spec.columns.map((col) =>
    typeof col === 'string' ? col : (col.label ?? (typeof col.value === 'string' ? col.value : '')),
  );

  const builtRows = rows.map((row, index) => {
    const ctx: TableContext<T> = { rows, index, min, max };
    return spec.columns.map((col): TableCell => {
      if (typeof col === 'string') {
        const value = row[col];
        return value === null || value === undefined ? fallback : String(value);
      }
      const raw = read(row, col.value);
      const text =
        raw === null || raw === undefined ? (col.empty ?? fallback) : col.format ? col.format(raw, row) : String(raw);
      const tone = typeof col.tone === 'function' ? col.tone(row, ctx) : col.tone;
      return tone ? { text, tone } : text;
    });
  });

  return declare({
    type: 'table',
    caption: spec.caption,
    columns,
    rows: builtRows,
    ...(spec.collapsed !== undefined ? { collapsed: spec.collapsed } : {}),
  });
}

// What a cell imports from 'notebook'. Each function only describes an output: the notebook
// draws it, so a cell that returns one stays plain data.
export const notebook = {
  lineChart: buildLineChart,
  barChart: buildBarChart,
  table: buildTable,
};
