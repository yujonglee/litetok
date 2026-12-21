import { defineCatalog, displayEntry, isDisplay, type DisplayNode } from './catalog.ts';

export type ChartScale = 'linear' | 'log';

export interface Series {
  readonly name: string;
  readonly values: readonly number[];
}

export interface LineChart {
  readonly type: 'line-chart';
  readonly title: string;
  readonly unit: string;
  readonly scale?: ChartScale;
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
  readonly scale?: ChartScale;
  readonly bars: readonly Bar[];
}

export type CellTone = 'primary' | 'subtle';
export type ToneResult = CellTone | false | null | undefined;
export type TableCell = string | { readonly text: string; readonly tone: CellTone };

export interface TableInteractiveOptions {
  readonly filterable?: boolean;
  readonly sortable?: boolean;
  readonly rowsPerPage?: number;
}

export interface Table {
  readonly type: 'table';
  readonly caption: string;
  readonly columns: readonly string[];
  readonly rows: readonly (readonly TableCell[])[];
  readonly collapsed?: boolean;
  readonly interactive?: TableInteractiveOptions;
}

export interface TabPanel {
  readonly label: string;
  readonly items: readonly Display[];
}

export interface TabsDisplay {
  readonly type: 'tabs';
  readonly tabs: readonly TabPanel[];
  readonly defaultIndex?: number;
}

export interface GridDisplay {
  readonly type: 'grid';
  readonly columns: 1 | 2 | 3 | 4;
  readonly items: readonly (readonly Display[])[];
}

export type BuiltinDisplay = LineChart | BarChart | Table | TabsDisplay | GridDisplay;

export type Display = DisplayNode;

export const builtinCatalog = defineCatalog({
  'line-chart': displayEntry<LineChart>({ description: 'Multi-series line chart with linear or log scale' }),
  'bar-chart': displayEntry<BarChart>({ description: 'Grouped bar chart with linear or log scale' }),
  table: displayEntry<Table>({ description: 'Static or interactive sortable/filterable table' }),
  tabs: displayEntry<TabsDisplay>({ description: 'Tabbed container of nested displays', slots: ['tabs'] }),
  grid: displayEntry<GridDisplay>({ description: 'Responsive multi-column grid of displays', slots: ['items'] }),
});

export type BuiltinCatalogSchema = typeof builtinCatalog.entries;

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
      readonly scale?: ChartScale;
      readonly labels: readonly L[];
      readonly labelFormat: (label: L) => string;
      readonly series: readonly Series[];
    };

export type BarChartSpec<T = Record<string, unknown>> =
  | Omit<BarChart, 'type'>
  | {
      readonly title: string;
      readonly unit: string;
      readonly scale?: ChartScale;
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

export type DataTableOptions = {
  readonly filterable?: boolean;
  readonly sortable?: boolean;
  readonly rowsPerPage?: number;
  readonly includeIndex?: boolean;
};

export type InteractiveTableSpec<T = Record<string, unknown>> = TableSpec<T> & DataTableOptions;

export type DisplayContent = Display | readonly Display[];

export interface TabEntry {
  readonly label: string;
  readonly content: DisplayContent;
}

export type TabsSpec =
  | readonly TabEntry[]
  | Readonly<Record<string, DisplayContent>>
  | { readonly tabs: readonly TabEntry[]; readonly defaultIndex?: number };

export type GridColumns = 1 | 2 | 3 | 4;

export type GridSpec =
  | readonly DisplayContent[]
  | { readonly columns?: GridColumns; readonly items: readonly DisplayContent[] };

const DEFAULT_EMPTY = '—';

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
  return builtinCatalog.declare({
    type: 'line-chart',
    title: spec.title,
    unit: spec.unit,
    ...(spec.scale !== undefined ? { scale: spec.scale } : {}),
    labels,
    series: spec.series,
  });
}

function buildBarChart<T = Record<string, unknown>>(spec: BarChartSpec<T>): BarChart {
  if (!('data' in spec)) {
    return builtinCatalog.declare({ ...spec, type: 'bar-chart' });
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
  return builtinCatalog.declare({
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
    return builtinCatalog.declare({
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

  return builtinCatalog.declare({
    type: 'table',
    caption: spec.caption,
    columns,
    rows: builtRows,
    ...(spec.collapsed !== undefined ? { collapsed: spec.collapsed } : {}),
  });
}

function buildDataTable<T = Record<string, unknown>>(spec: InteractiveTableSpec<T>): Table {
  const base = buildTable(spec);
  const columns = spec.includeIndex ? ['#', ...base.columns] : base.columns;
  const rows = spec.includeIndex
    ? base.rows.map((row, index) => [{ text: String(index), tone: 'subtle' as const }, ...row])
    : base.rows;
  const rowsPerPage = spec.rowsPerPage === undefined ? 25 : spec.rowsPerPage > 0 ? spec.rowsPerPage : undefined;
  return builtinCatalog.declare({
    ...base,
    columns,
    rows,
    interactive: {
      filterable: spec.filterable ?? true,
      sortable: spec.sortable ?? true,
      ...(rowsPerPage !== undefined ? { rowsPerPage } : {}),
    },
  });
}

function toDisplayList(content: DisplayContent): readonly Display[] {
  const list = Array.isArray(content) ? content : [content];
  if (!list.every(isDisplay)) {
    throw new TypeError('widget content must be a notebook display (table, chart, or widget)');
  }
  return list;
}

function buildTabs(spec: TabsSpec): TabsDisplay {
  let entries: readonly TabEntry[];
  let defaultIndex: number | undefined;
  if (Array.isArray(spec)) {
    entries = spec;
  } else if ('tabs' in spec && Array.isArray(spec.tabs)) {
    entries = spec.tabs;
    defaultIndex = typeof spec.defaultIndex === 'number' ? spec.defaultIndex : undefined;
  } else {
    entries = Object.entries(spec as Readonly<Record<string, DisplayContent>>).map(([label, content]) => ({
      label,
      content,
    }));
  }
  return builtinCatalog.declare({
    type: 'tabs',
    tabs: entries.map((entry) => ({ label: entry.label, items: toDisplayList(entry.content) })),
    ...(defaultIndex !== undefined ? { defaultIndex } : {}),
  });
}

function buildGrid(spec: GridSpec, options?: { readonly columns?: GridColumns }): GridDisplay {
  const isObject = !Array.isArray(spec) && 'items' in spec;
  const items = isObject ? spec.items : spec;
  const columns = (isObject ? spec.columns : options?.columns) ?? 2;
  return builtinCatalog.declare({
    type: 'grid',
    columns,
    items: items.map(toDisplayList),
  });
}

export const widgets = {
  tabs: buildTabs,
  grid: buildGrid,
} as const;

// What a cell imports from 'notebook'. Each function only describes an output: the notebook
// draws it, so a cell that returns one stays plain data.
export const notebook = {
  lineChart: buildLineChart,
  barChart: buildBarChart,
  table: buildTable,
  dataTable: buildDataTable,
  widgets,
};
