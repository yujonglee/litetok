import * as Cell from '@stopdividingbyfour/notebook-react/cell';
import { Button } from '@stopdividingbyfour/ui/components/button';
import { Input } from '@stopdividingbyfour/ui/components/input';
import { cn } from '@stopdividingbyfour/ui/lib/utils';
import { ImageUp } from 'lucide-react';
import { type DragEvent, useEffect, useId, useRef, useState } from 'react';
import { imageDimensions } from 'stopdividingbyfour/wasm';
import {
  type Detail,
  DETAILS,
  gridSum,
  IMAGE_MODELS,
  type ImageGrid,
  imageFormula,
  imageGrid,
  type Size,
} from '../../lib/image-grid';
import rules from '../../lib/image-grid.ts?rules';

const MAX_SIDE = 20_000;
const OPENAI_MAX_PATCHES = 30_000;
const MODELS = IMAGE_MODELS.map((model) => ({ model, formula: imageFormula(rules, model) }));

function validSide(side: string): number | undefined {
  const value = Number(side);
  return Number.isInteger(value) && value >= 1 && value <= MAX_SIDE ? value : undefined;
}

export function ImageTokens() {
  const id = useId();
  const fileRef = useRef<HTMLInputElement>(null);
  const selection = useRef(0);
  const [width, setWidth] = useState('1920');
  const [height, setHeight] = useState('1080');
  const [detail, setDetail] = useState<Detail>('high');
  const [model, setModel] = useState(MODELS[0]!.model);
  const [hovered, setHovered] = useState<string>();
  const [preview, setPreview] = useState<string>();
  const [error, setError] = useState<string>();
  const [lastSize, setLastSize] = useState<Size>({ width: 1920, height: 1080 });

  useEffect(() => () => void (preview && URL.revokeObjectURL(preview)), [preview]);
  useEffect(
    () => () => {
      selection.current++;
    },
    [],
  );

  const parsed = { width: validSide(width), height: validSide(height) };
  const invalid = parsed.width === undefined || parsed.height === undefined;

  function resize(nextWidth: string, nextHeight: string) {
    selection.current++;
    setWidth(nextWidth);
    setHeight(nextHeight);
    setPreview(undefined);
    setError(undefined);
    const next = { width: validSide(nextWidth), height: validSide(nextHeight) };
    if (next.width !== undefined && next.height !== undefined) {
      setLastSize({ width: next.width, height: next.height });
    }
  }

  async function open(file: File | undefined) {
    if (!file) return;
    const request = ++selection.current;
    let url: string | undefined;
    try {
      const size = imageDimensions(new Uint8Array(await file.arrayBuffer()));
      if (request !== selection.current) return;
      if (size.width > MAX_SIDE || size.height > MAX_SIDE) {
        setError(`Use an image up to ${MAX_SIDE.toLocaleString('en-US')} pixels per side.`);
        return;
      }
      // The browser applies EXIF orientation when it decodes the stored pixels.
      url = URL.createObjectURL(file);
      const image = new Image();
      image.src = url;
      await image.decode();
      if (request !== selection.current) return;
      resize(String(image.naturalWidth), String(image.naturalHeight));
      setPreview(url);
      url = undefined;
    } catch {
      if (request === selection.current) setError('Could not read the image. Use a PNG, JPEG, WebP, or GIF.');
    } finally {
      if (url) URL.revokeObjectURL(url);
    }
  }

  const shown = hovered ?? model;
  const grids = MODELS.map(({ model, formula }) => ({ model, grid: imageGrid(formula, lastSize, detail) }));
  const { grid } = grids.find(({ model }) => model === shown)!;
  const largest = Math.max(...grids.map(({ grid }) => grid.tokens));
  const resized = grid.size.width !== lastSize.width || grid.size.height !== lastSize.height;

  return (
    <Cell.Content
      data-slot="image-tokens"
      className="flex flex-col"
      onDragOver={(event: DragEvent) => event.preventDefault()}
      onDrop={(event: DragEvent) => {
        event.preventDefault();
        void open(event.dataTransfer.files[0]);
      }}
    >
      <Cell.Header>
        <div className="flex flex-wrap items-center gap-2">
          <Button type="button" variant="outline" size="xs" onClick={() => fileRef.current?.click()}>
            <ImageUp aria-hidden="true" className="size-3.5" />
            Choose or drop an image
          </Button>
          <input
            ref={fileRef}
            type="file"
            accept="image/png,image/jpeg,image/webp,image/gif"
            aria-label="Image file"
            className="hidden"
            onChange={(event) => {
              void open(event.target.files?.[0]);
              event.target.value = '';
            }}
          />
          <div className="flex items-center gap-1.5 text-xs text-muted-foreground">
            <Input
              aria-label="Width in pixels"
              inputMode="numeric"
              value={width}
              aria-invalid={parsed.width === undefined}
              onChange={(event) => resize(event.target.value, height)}
              className="h-7 w-18 bg-card px-2 font-mono text-xs md:text-xs"
            />
            ×
            <Input
              aria-label="Height in pixels"
              inputMode="numeric"
              value={height}
              aria-invalid={parsed.height === undefined}
              onChange={(event) => resize(width, event.target.value)}
              className="h-7 w-18 bg-card px-2 font-mono text-xs md:text-xs"
            />
            px
          </div>
        </div>
        <fieldset className="flex items-center gap-1 text-xs">
          <legend className="sr-only">Detail level</legend>
          {DETAILS.map((value) => (
            <label
              key={value}
              className="cursor-pointer rounded-full px-2.5 py-1 text-muted-foreground has-checked:bg-muted has-checked:font-medium has-checked:text-foreground has-focus-visible:ring-2 has-focus-visible:ring-ring"
            >
              <input
                type="radio"
                name={`${id}-detail`}
                checked={detail === value}
                onChange={() => setDetail(value)}
                className="sr-only"
              />
              {value}
            </label>
          ))}
        </fieldset>
      </Cell.Header>

      {(invalid || error) && (
        <p role="alert" className="px-3.5 pt-3 text-xs text-destructive">
          {error ?? `Enter whole pixels from 1 to ${MAX_SIDE.toLocaleString('en-US')}.`}
        </p>
      )}

      <div className="grid gap-4 p-3.5 sm:grid-cols-2">
        <div className="flex min-w-0 flex-col gap-2">
          <GridPreview grid={grid} preview={preview} />
          <div aria-live="polite" className="text-xs tabular-nums">
            <p data-slot="image-tokens-formula" className="font-mono text-foreground">
              {gridSum(grid)}
            </p>
            <p className="mt-1 text-muted-foreground">
              {grid.columns * grid.rows > OPENAI_MAX_PATCHES
                ? 'The API rejects images above 30,000 patches.'
                : resized
                  ? `Resized to ${grid.size.width} × ${grid.size.height} first`
                  : 'Counted at full size'}
            </p>
          </div>
        </div>

        <fieldset className="flex min-w-0 flex-col gap-0.5" onPointerLeave={() => setHovered(undefined)}>
          <legend className="sr-only">Model</legend>
          {grids.map(({ model: name, grid: { tokens } }) => (
            <label
              key={name}
              onPointerEnter={(event) => event.pointerType === 'mouse' && setHovered(name)}
              className="cursor-pointer rounded-md px-2.5 py-1.5 text-xs hover:bg-muted/60 has-checked:bg-muted has-focus-visible:ring-2 has-focus-visible:ring-ring"
            >
              <input
                type="radio"
                name={`${id}-model`}
                checked={model === name}
                onChange={() => {
                  setModel(name);
                  setHovered(undefined);
                }}
                className="sr-only"
              />
              <span className="flex justify-between gap-3 font-mono">
                <span className="truncate">{name}</span>
                <span className="tabular-nums">{tokens.toLocaleString('en-US')}</span>
              </span>
              <span aria-hidden="true" className="mt-1.5 block h-1.5 rounded-full bg-border">
                <span
                  className={cn('block h-full rounded-full', shown === name ? 'bg-primary' : 'bg-muted-foreground/50')}
                  style={{ width: `${(100 * tokens) / largest}%` }}
                />
              </span>
            </label>
          ))}
        </fieldset>
      </div>

      <p className="border-t border-border px-3.5 py-2.5 text-[11px] text-muted-foreground">
        Your image stays in this browser. Claude has no detail setting, so its counts do not change with it.
      </p>
    </Cell.Content>
  );
}

function GridPreview({ grid, preview }: { grid: ImageGrid; preview: string | undefined }) {
  const pattern = useId();
  const { width, height } = grid.size;
  return (
    <div className="flex h-56 items-center justify-center rounded-md bg-muted/50 p-2">
      <svg
        role="img"
        aria-label={`Image divided into ${grid.columns} × ${grid.rows} ${grid.unit}`}
        viewBox={`0 0 ${width} ${height}`}
        className="size-full"
      >
        <rect width={width} height={height} className="fill-primary/10" />
        {preview && <image href={preview} width={width} height={height} preserveAspectRatio="none" />}
        <defs>
          <pattern id={pattern} width={grid.cell.width} height={grid.cell.height} patternUnits="userSpaceOnUse">
            <path
              d={`M ${grid.cell.width} 0 H 0 V ${grid.cell.height}`}
              className="fill-none stroke-primary/70"
              strokeWidth={Math.max(width, height) / 500}
            />
          </pattern>
        </defs>
        <rect width={width} height={height} fill={`url(#${pattern})`} />
        <rect
          width={width}
          height={height}
          className="fill-none stroke-primary"
          strokeWidth="1.5"
          vectorEffect="non-scaling-stroke"
        />
      </svg>
    </div>
  );
}
