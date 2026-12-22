import { type ModelMap, resolveModel } from './model-catalog.ts';

export type Detail = 'low' | 'high' | 'auto';
export const DETAILS: readonly Detail[] = ['low', 'high', 'auto'];

export interface Size {
  readonly width: number;
  readonly height: number;
}

interface PatchLimits {
  max_dim?: number;
  max_patches?: number;
}

/** `ImageFormula` as the registry writes it in `media/image/*.toml`. */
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
  | {
      type: 'smart_resize';
      patch_size: number;
      min_patches: number;
      max_patches: number;
      small_side: 'round' | 'scale' | 'clamp';
      row_tokens?: number;
      boundary_tokens?: number;
    }
  | { type: 'inkling'; patch_size: number }
  | { type: 'deep_seek_v41'; min_pixels: number; low_max_dim?: number }
  | { type: 'nemotron_grid'; patch_size: number; min_patches: number; max_patches: number }
  | { type: 'phi4_tile'; tile_size: number; max_tiles: number; patch_size: number }
  | { type: 'aspect_tile'; tile_size: number; max_tiles: number; tile_tokens: number }
  | {
      type: 'liquid_tile';
      patch_size: number;
      min_patches: number;
      max_patches: number;
      tile_size: number;
      max_tiles: number;
    }
  | {
      type: 'gemini_crop';
      max_dim: number;
      small_threshold: number;
      min_crop: number;
      max_crop: number;
      crop_tokens: number;
    }
  | { type: 'moon_vit'; patch_size: number; max_edge: number; max_patches: number }
  | { type: 'budget_grid'; patch_size: number; max_patches: number }
  | { type: 'gemini_tile'; small_threshold: number; small_tokens: number; tile_size: number; tile_tokens: number }
  | {
      type: 'cohere_tile';
      auto_threshold: number;
      max_dim: number;
      short_side: number;
      tile_size: number;
      tile_tokens: number;
    }
  | { type: 'best_fit_tile'; tile_size: number; max_tiles: number; tile_tokens: number; boundary_tokens?: number }
  | { type: 'pixel_area'; min_pixels: number; max_pixels: number; pixels_per_token: number }
  | { type: 'fixed'; tokens: number; low_tokens: number };

export interface ImageRules extends ModelMap {
  formulas: Record<string, ImageFormula>;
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

function patchGrid(size: Size, patch: number, max: number, min?: number, minSide = 0): Layout {
  let columns = Math.max(minSide, roundHalfToEven(size.width / patch));
  let rows = Math.max(minSide, roundHalfToEven(size.height / patch));
  if (min === undefined || columns * rows > max) {
    ({ columns, rows } = budgetGrid(size, max));
  } else if (columns * rows < min) {
    columns = Math.min(max, Math.ceil(Math.sqrt((min * size.width) / size.height)));
    rows = Math.min(max, Math.ceil(Math.sqrt((min * size.height) / size.width)));
  }
  return {
    size: { width: columns * patch, height: rows * patch },
    cell: square(patch),
    unit: 'patches',
    rate: 1,
  };
}

function aspectCanvas(size: Size, tile: number, minimum: number, limit: number) {
  let best = { columns: 1, rows: 1 };
  let error = Infinity;
  for (let count = minimum; count <= limit; count++) {
    for (let rows = 1; rows <= count; rows++) {
      if (count % rows !== 0) continue;
      const columns = count / rows;
      const diff = Math.abs(size.width * rows - size.height * columns);
      const tie = diff * best.rows === error * rows;
      const filled = 2 * size.width * size.height > tile * tile * count;
      if (diff * best.rows < error * rows || (tie && filled)) {
        best = { columns, rows };
        error = diff;
      }
    }
  }
  return best;
}

function bestFitCanvas(size: Size, tile: number, limit: number) {
  const needed = cover(size, tile);
  if (needed.columns * needed.rows <= limit) return needed;
  let best = { columns: 1, rows: 1 };
  let bestScale = 0;
  for (let columns = 1; columns <= limit; columns++) {
    for (let rows = 1; columns * rows <= limit; rows++) {
      const scale = Math.min(columns * size.height, rows * size.width);
      if (scale > bestScale || (scale === bestScale && columns * rows < best.columns * best.rows)) {
        bestScale = scale;
        best = { columns, rows };
      }
    }
  }
  return best;
}

function deepSeekGrid(size: Size, minPixels: number) {
  const { width, height } = size;
  const w = Math.max(width, Math.floor(Math.sqrt((minPixels * width) / height)));
  const h = Math.max(height, Math.floor(Math.sqrt((minPixels * height) / width)));
  const columns = Math.ceil(w / 42);
  const rows = Math.ceil(h / 42);
  if (rows * (columns + 1) + 2 <= 1024) return { columns, rows };
  const x = Math.floor(Math.sqrt((1022 * w) / h + 0.25) - 0.5);
  const y = Math.floor((Math.sqrt(h * h + 4 * 1022 * h * w) - h) / (2 * w));
  if (x < 1) return { columns: 1, rows: 511 };
  if (y < 1) return { columns: 1021, rows: 1 };
  const [num, den] = x * h <= y * w ? ([x, w] as const) : ([y, h] as const);
  const grid = (side: number) => Math.ceil(Math.floor((side * 3 * num) / den) / 3);
  return { columns: grid(w), rows: grid(h) };
}

function nemotronGrid(size: Size, patch: number, min: number, max: number) {
  const round = (side: number) => roundHalfToEven(side / patch + 0.5);
  let width = round(size.width);
  let height = round(size.height);
  if (width * height > max) {
    const grid = budgetGrid({ width, height }, max);
    width = grid.columns;
    height = grid.rows;
  }
  if (width * height < min) {
    const columns = Math.ceil(Math.sqrt((min * width) / height));
    height = Math.ceil(Math.sqrt((min * height) / width));
    width = columns;
  }
  const even = (side: number, other: number) => {
    if (side % 2 === 0) return side;
    return (side + 1) * other <= max ? side + 1 : Math.max(2, side - 1);
  };
  height = even(height, width);
  width = even(width, height);
  return { width: width * patch, height: height * patch };
}

/** A flat cost is one cell the size of the image. */
const whole = (size: Size, rate: number): Layout => ({ size, cell: size, unit: 'image', rate });

function layout(formula: ImageFormula, size: Size, detail: Detail): Layout {
  switch (formula.type) {
    case 'fixed':
      return whole(size, detail === 'low' ? formula.low_tokens : formula.tokens);
    case 'pixel_area': {
      const pixels = Math.min(formula.max_pixels, Math.max(formula.min_pixels, size.width * size.height));
      return whole(size, Math.floor(pixels / formula.pixels_per_token));
    }
    case 'deep_seek_v41': {
      const fitted = detail === 'low' && formula.low_max_dim ? fitSide(size, long(size), formula.low_max_dim) : size;
      const { columns, rows } = deepSeekGrid(fitted, formula.min_pixels);
      return {
        size: { width: columns * 42, height: rows * 42 },
        cell: square(42),
        unit: 'patches',
        rate: 1,
        base: rows + 2,
      };
    }
    case 'nemotron_grid':
      return {
        size: nemotronGrid(size, formula.patch_size, formula.min_patches, formula.max_patches),
        cell: square(formula.patch_size * 2),
        unit: 'patches',
        rate: 1,
      };
    case 'phi4_tile': {
      const { tile_size: tile, patch_size: patch, max_tiles: limit } = formula;
      const needed = cover(size, tile);
      const { columns, rows } = needed.columns * needed.rows <= limit ? needed : aspectCanvas(size, tile, 1, limit);
      const fitted =
        columns * size.height < rows * size.width
          ? scale(size, columns * tile, size.width)
          : scale(size, rows * tile, size.height);
      const globalSide = Math.ceil(tile / patch);
      return {
        size: fitted,
        cell: square(patch),
        unit: 'patches',
        rate: 1,
        base: globalSide * (globalSide + 1) + 1 + Math.ceil(fitted.height / patch),
      };
    }
    case 'inkling':
      return {
        size: { width: size.width + 1, height: size.height },
        cell: square(formula.patch_size),
        unit: 'patches',
        rate: 1,
      };
    case 'gemini_crop': {
      const fitted = fitSide(size, long(size), formula.max_dim);
      if (long(fitted) <= formula.small_threshold) return whole(fitted, formula.crop_tokens);
      const crop = Math.min(formula.max_crop, Math.max(formula.min_crop, Math.floor((2 * short(fitted)) / 3)));
      return { size: fitted, cell: square(crop), unit: 'tiles', rate: formula.crop_tokens };
    }
    case 'liquid_tile': {
      const { patch_size: patch, tile_size: tile } = formula;
      const thumbnail = patchGrid(size, patch, formula.max_patches, formula.min_patches, 1);
      const rounded = (side: number) => Math.max(patch / 2, roundHalfToEven(side / patch) * patch);
      if (formula.max_tiles < 2 || rounded(size.width) * rounded(size.height) <= 2 * tile * tile) return thumbnail;
      const { columns, rows } = aspectCanvas(size, tile, 2, formula.max_tiles);
      return {
        size: { width: columns * tile, height: rows * tile },
        cell: square(tile),
        unit: 'tiles',
        rate: formula.max_patches,
        base: (thumbnail.size.width / patch) * (thumbnail.size.height / patch),
      };
    }
    case 'aspect_tile':
    case 'best_fit_tile': {
      const { columns, rows } =
        formula.type === 'aspect_tile'
          ? aspectCanvas(size, formula.tile_size, 1, formula.max_tiles)
          : bestFitCanvas(size, formula.tile_size, formula.max_tiles);
      return {
        size: { width: columns * formula.tile_size, height: rows * formula.tile_size },
        cell: square(formula.tile_size),
        unit: 'tiles',
        rate: formula.tile_tokens,
        base:
          (columns * rows > 1 ? formula.tile_tokens : 0) +
          (formula.type === 'best_fit_tile' ? (formula.boundary_tokens ?? 0) : 0),
      };
    }
    case 'budget_grid':
      return patchGrid(size, formula.patch_size, formula.max_patches);
    case 'smart_resize': {
      const fitted =
        formula.small_side === 'scale' && short(size) < formula.patch_size
          ? scale(size, formula.patch_size, short(size))
          : size;
      const grid = patchGrid(
        fitted,
        formula.patch_size,
        formula.max_patches,
        formula.min_patches,
        formula.small_side === 'clamp' ? 1 : 0,
      );
      const rows = grid.size.height / formula.patch_size;
      return { ...grid, base: (formula.row_tokens ?? 0) * rows + (formula.boundary_tokens ?? 0) };
    }
    case 'moon_vit': {
      const patches = (side: number) => Math.max(1, Math.floor(side / formula.patch_size));
      const count = patches(size.width) * patches(size.height);
      const fitted = fitSide(size, long(size), formula.max_edge);
      const side = (value: number, limit: number) =>
        Math.max(1, Math.min(limit, Math.floor(Math.sqrt((value * value * formula.max_patches) / count))));
      return {
        size: { width: side(size.width, fitted.width), height: side(size.height, fitted.height) },
        cell: square(2 * formula.patch_size),
        unit: 'patches',
        rate: 1,
      };
    }
    case 'cohere_tile':
    case 'open_ai_tile': {
      if (formula.type === 'cohere_tile') {
        if (detail === 'low' || (detail === 'auto' && long(size) <= formula.auto_threshold)) {
          return whole(size, formula.tile_tokens);
        }
      } else if (detail === 'low') return whole(size, formula.low_tokens);
      const fitted = fitSide(size, long(size), formula.max_dim);
      return {
        size: fitSide(fitted, short(fitted), formula.short_side),
        cell: square(formula.tile_size),
        unit: 'tiles',
        rate: formula.tile_tokens,
        base: formula.type === 'cohere_tile' ? formula.tile_tokens : formula.base_tokens,
      };
    }
    case 'gemini_tile':
      if (long(size) <= formula.small_threshold) return whole(size, formula.small_tokens);
      return { size, cell: square(formula.tile_size), unit: 'tiles', rate: formula.tile_tokens };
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
  if (spec === undefined) throw new Error(`No image rule for ${model}`);
  return rules.formulas[spec]!;
}
