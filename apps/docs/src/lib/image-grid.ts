import { type ModelMap, resolveModel } from './model-catalog.ts';

export type Detail = 'low' | 'high' | 'auto';
export const DETAILS: readonly Detail[] = ['low', 'high', 'auto'];
export const IMAGE_MODELS = [
  'gpt-6-astra',
  'gpt-5.4',
  'gpt-5.1',
  'claude-opus-5-5',
  'claude-haiku-4-5',
  'gemini-3.8-flash',
];

export interface Size {
  readonly width: number;
  readonly height: number;
}

interface PatchLimits {
  max_dim?: number;
  max_patches?: number;
}

/** Registry formulas the notebook can draw. */
export type ImageFormula =
  | {
      type: 'open_ai_tile';
      low_tokens: number;
      base_tokens: number;
      tile_tokens: number;
      max_dim: number;
      short_side: number;
      tile_size: number;
    }
  | ({ type: 'patch'; patch_size: number; multiplier_num: number; multiplier_den: number } & Record<
      Detail,
      PatchLimits
    >)
  | { type: 'anthropic_patch'; patch_size: number; max_edge: number; max_patches: number }
  | { type: 'fixed'; tokens: number; low_tokens: number };

export interface ImageRules extends ModelMap {
  formulas: Record<string, { type: string }>;
}

export function isDrawable(formula: { type: string }): formula is ImageFormula {
  return ['patch', 'open_ai_tile', 'anthropic_patch', 'fixed'].includes(formula.type);
}

/** What a formula decides: the resized image, the cell that divides it, and the price of a cell. */
interface Layout {
  readonly size: Size;
  readonly cell: Size;
  readonly unit: 'image' | 'tiles' | 'patches';
  readonly rate: number;
  readonly base?: number;
}

export interface ImageGrid extends Required<Layout> {
  readonly columns: number;
  readonly rows: number;
  readonly tokens: number;
}

function scale({ width, height }: Size, num: number, den: number, round = Math.floor): Size {
  const side = (value: number) => Math.max(1, round((value * num) / den));
  return { width: side(width), height: side(height) };
}

const long = ({ width, height }: Size) => Math.max(width, height);
const short = ({ width, height }: Size) => Math.min(width, height);

function fitSide(size: Size, side: number, max: number, round?: (value: number) => number): Size {
  return side > max ? scale(size, max, side, round) : size;
}

function cover({ width, height }: Size, cell: number) {
  return { columns: Math.ceil(width / cell), rows: Math.ceil(height / cell) };
}

function budgetGrid(size: Size, budget: number) {
  const clamp = (value: number) => Math.min(budget, Math.max(1, Math.floor(Math.sqrt(value))));
  const columns = clamp(Math.floor((budget * size.width) / size.height));
  const rows = clamp(Math.floor((budget * size.height) / size.width));
  return { columns, rows };
}

function fitPatches(size: Size, cell: number, budget: number): Size {
  const grid = cover(size, cell);
  if (grid.columns * grid.rows <= budget) return size;
  const { columns, rows } = budgetGrid(size, budget);
  return columns * size.height <= rows * size.width
    ? scale(size, cell * columns, size.width)
    : scale(size, cell * rows, size.height);
}

function roundHalfToEven(value: number): number {
  const floor = Math.floor(value);
  if (value - floor !== 0.5) return Math.round(value);
  return floor % 2 === 0 ? floor : floor + 1;
}

function fitPatchedSides(size: Size, patch: number, maxSide: number, maxPatches: number): Size {
  const fits = (candidate: Size) => {
    const { columns, rows } = cover(candidate, patch);
    return Math.max(columns, rows) * patch <= maxSide && columns * rows <= maxPatches;
  };
  if (fits(size)) return size;
  const at = (side: number) => scale(size, side, long(size), roundHalfToEven);
  let fitting = 1;
  let tooLarge = long(size);
  while (tooLarge - fitting > 1) {
    const mid = Math.floor((fitting + tooLarge) / 2);
    if (fits(at(mid))) fitting = mid;
    else tooLarge = mid;
  }
  return at(fitting);
}

const square = (side: number): Size => ({ width: side, height: side });

/** A flat cost is one cell the size of the image. */
const whole = (size: Size, rate: number): Layout => ({ size, cell: size, unit: 'image', rate });

function layout(formula: ImageFormula, size: Size, detail: Detail): Layout {
  switch (formula.type) {
    case 'fixed':
      return whole(size, detail === 'low' ? formula.low_tokens : formula.tokens);
    case 'open_ai_tile': {
      if (detail === 'low') return whole(size, formula.low_tokens);
      const fitted = fitSide(size, long(size), formula.max_dim);
      return {
        size: fitSide(fitted, short(fitted), formula.short_side),
        cell: square(formula.tile_size),
        unit: 'tiles',
        rate: formula.tile_tokens,
        base: formula.base_tokens,
      };
    }
    case 'patch': {
      const { max_dim = Infinity, max_patches = Infinity } = formula[detail];
      return {
        size: fitPatches(fitSide(size, long(size), max_dim, Math.round), formula.patch_size, max_patches),
        cell: square(formula.patch_size),
        unit: 'patches',
        rate: formula.multiplier_num / formula.multiplier_den,
      };
    }
    case 'anthropic_patch':
      return {
        size: fitPatchedSides(size, formula.patch_size, formula.max_edge, formula.max_patches),
        cell: square(formula.patch_size),
        unit: 'patches',
        rate: 1,
      };
  }
}

export function imageGrid(formula: ImageFormula, original: Size, detail: Detail): ImageGrid {
  const { base = 0, ...rest } = layout(formula, original, detail);
  const columns = Math.ceil(rest.size.width / rest.cell.width);
  const rows = Math.ceil(rest.size.height / rest.cell.height);
  // Rates have at most two decimals. Whole hundredths keep the ceiling exact.
  const tokens = base + Math.ceil((columns * rows * Math.round(rest.rate * 100)) / 100);
  return { ...rest, base, columns, rows, tokens };
}

/** The sum behind a grid, such as `70 + 3 × 2 tiles × 140 = 910`. */
export function gridSum({ base, columns, rows, unit, rate, tokens }: ImageGrid): string {
  const count = (value: number) => value.toLocaleString('en-US');
  return [
    base > 0 && `${count(base)} +`,
    `${columns} × ${rows} ${unit}`,
    rate !== 1 && `× ${count(rate)}`,
    `= ${count(tokens)}`,
  ]
    .filter(Boolean)
    .join(' ');
}

export function imageFormula(rules: ImageRules, model: string): ImageFormula {
  const spec = resolveModel(rules, model);
  const formula = spec === undefined ? undefined : rules.formulas[spec];
  if (!formula) throw new Error(`No image rule for ${model}`);
  if (!isDrawable(formula)) throw new Error(`Cannot draw ${formula.type} for ${model}`);
  return formula;
}
