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

export type TableCell = string | { readonly text: string; readonly tone: 'primary' | 'subtle' };

export interface Table {
  readonly type: 'table';
  readonly caption: string;
  readonly columns: readonly string[];
  readonly rows: readonly (readonly TableCell[])[];
  readonly collapsed?: boolean;
}

export type Display = LineChart | BarChart | Table;

const displays = new WeakSet<object>();

function declare<D extends Display>(display: D): D {
  displays.add(display);
  return display;
}

export function isDisplay(value: unknown): value is Display {
  return typeof value === 'object' && value !== null && displays.has(value);
}

// What a cell imports from 'notebook'. Each function only describes an output: the notebook
// draws it, so a cell that returns one stays plain data.
export const notebook = {
  lineChart: (spec: Omit<LineChart, 'type'>): LineChart => declare({ ...spec, type: 'line-chart' }),
  barChart: (spec: Omit<BarChart, 'type'>): BarChart => declare({ ...spec, type: 'bar-chart' }),
  table: (spec: Omit<Table, 'type'>): Table => declare({ ...spec, type: 'table' }),
};
