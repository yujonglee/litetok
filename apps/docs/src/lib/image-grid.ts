export type Detail = 'low' | 'high' | 'auto';
export const DETAILS: readonly Detail[] = ['low', 'high', 'auto'];

export interface Size {
  readonly width: number;
  readonly height: number;
}

/** How a provider divides an image, and the sum that gives its token count. */
export interface ImageGrid {
  /** The image the grid covers, after the provider's downscale. */
  readonly size: Size;
  /** Side of one square cell in pixels. Absent when the cost is flat. */
  readonly cell?: number;
  readonly columns: number;
  readonly rows: number;
  readonly formula: string;
  readonly tokens: number;
  readonly rejected?: boolean;
}

interface PatchLimits {
  maxSide?: number;
  maxPatches?: number;
}

type Rule =
  | { kind: 'tile'; base: number; tile: number }
  | { kind: 'patch'; low: PatchLimits; high: PatchLimits; auto: PatchLimits }
  | { kind: 'anthropic'; maxSide: number; maxPatches: number }
  | { kind: 'fixed'; tokens: number; low: number };

const TILE = 512;
const OPENAI_PATCH = 32;
const OPENAI_MULTIPLIER = { num: 12, den: 10 };
const OPENAI_REJECTED_ABOVE = 30_000;
const ANTHROPIC_PATCH = 28;

/** The counts come from the package. These rules only draw its grids, and a test holds them equal. */
const RULES = {
  'gpt-6-astra': {
    kind: 'patch',
    low: { maxSide: 512 },
    high: { maxSide: 65_535, maxPatches: 2500 },
    auto: { maxSide: 65_535 },
  },
  'gpt-5.4': {
    kind: 'patch',
    low: { maxSide: 2048, maxPatches: 6144 },
    high: { maxSide: 2048, maxPatches: 2500 },
    auto: { maxSide: 2048, maxPatches: 2500 },
  },
  'gpt-5.1': { kind: 'tile', base: 70, tile: 140 },
  'claude-opus-5-5': { kind: 'anthropic', maxSide: 2576, maxPatches: 4784 },
  'claude-haiku-4-5': { kind: 'anthropic', maxSide: 1568, maxPatches: 1568 },
  'gemini-3.8-flash': { kind: 'fixed', tokens: 1120, low: 280 },
} as const satisfies Record<string, Rule>;

export type ImageModel = keyof typeof RULES;
export const IMAGE_MODELS = Object.keys(RULES) as ImageModel[];

const count = (value: number) => value.toLocaleString('en-US');

function scale({ width, height }: Size, num: number, den: number, round = Math.floor): Size {
  const side = (value: number) => Math.max(1, round((value * num) / den));
  return { width: side(width), height: side(height) };
}

function fitSide(size: Size, side: number, max: number, round?: (value: number) => number): Size {
  return side > max ? scale(size, max, side, round) : size;
}

function cover({ width, height }: Size, cell: number) {
  return { columns: Math.ceil(width / cell), rows: Math.ceil(height / cell) };
}

function fitPatches(size: Size, cell: number, budget: number): Size {
  const grid = cover(size, cell);
  if (grid.columns * grid.rows <= budget) return size;
  const clamp = (value: number) => Math.min(budget, Math.max(1, Math.floor(Math.sqrt(value))));
  const columns = clamp(Math.floor((budget * size.width) / size.height));
  const rows = clamp(Math.floor((budget * size.height) / size.width));
  return columns * size.height <= rows * size.width
    ? scale(size, cell * columns, size.width)
    : scale(size, cell * rows, size.height);
}

function roundHalfToEven(value: number): number {
  const floor = Math.floor(value);
  if (value - floor !== 0.5) return Math.round(value);
  return floor % 2 === 0 ? floor : floor + 1;
}

function fitAnthropic(size: Size, maxSide: number, maxPatches: number): Size {
  const fits = (candidate: Size) => {
    const { columns, rows } = cover(candidate, ANTHROPIC_PATCH);
    return Math.max(columns, rows) * ANTHROPIC_PATCH <= maxSide && columns * rows <= maxPatches;
  };
  if (fits(size)) return size;
  const long = Math.max(size.width, size.height);
  const at = (side: number) => scale(size, side, long, roundHalfToEven);
  let fitting = 1;
  let tooLarge = long;
  while (tooLarge - fitting > 1) {
    const mid = Math.floor((fitting + tooLarge) / 2);
    if (fits(at(mid))) fitting = mid;
    else tooLarge = mid;
  }
  return at(fitting);
}

export function imageGrid(model: ImageModel, original: Size, detail: Detail): ImageGrid {
  const rule: Rule = RULES[model];
  const flat = (tokens: number, formula: string): ImageGrid => ({
    size: original,
    columns: 1,
    rows: 1,
    tokens,
    formula,
  });

  switch (rule.kind) {
    case 'fixed':
      return flat(detail === 'low' ? rule.low : rule.tokens, 'Flat cost at any image size');
    case 'tile': {
      if (detail === 'low') return flat(rule.base, 'Flat cost at low detail');
      let size = fitSide(original, Math.max(original.width, original.height), 2048);
      size = fitSide(size, Math.min(size.width, size.height), 768);
      const { columns, rows } = cover(size, TILE);
      const tokens = rule.base + columns * rows * rule.tile;
      return {
        size,
        cell: TILE,
        columns,
        rows,
        tokens,
        formula: `${rule.base} + ${columns} × ${rows} tiles × ${rule.tile} = ${count(tokens)}`,
      };
    }
    case 'patch': {
      const { maxSide = Infinity, maxPatches = Infinity } = rule[detail];
      const size = fitPatches(
        fitSide(original, Math.max(original.width, original.height), maxSide, Math.round),
        OPENAI_PATCH,
        maxPatches,
      );
      const { columns, rows } = cover(size, OPENAI_PATCH);
      const tokens = Math.ceil((columns * rows * OPENAI_MULTIPLIER.num) / OPENAI_MULTIPLIER.den);
      return {
        size,
        cell: OPENAI_PATCH,
        columns,
        rows,
        tokens,
        rejected: columns * rows > OPENAI_REJECTED_ABOVE,
        formula: `${columns} × ${rows} patches × ${OPENAI_MULTIPLIER.num / OPENAI_MULTIPLIER.den} = ${count(tokens)}`,
      };
    }
    case 'anthropic': {
      const size = fitAnthropic(original, rule.maxSide, rule.maxPatches);
      const { columns, rows } = cover(size, ANTHROPIC_PATCH);
      const tokens = columns * rows;
      return {
        size,
        cell: ANTHROPIC_PATCH,
        columns,
        rows,
        tokens,
        formula: `${columns} × ${rows} patches = ${count(tokens)}`,
      };
    }
  }
}
