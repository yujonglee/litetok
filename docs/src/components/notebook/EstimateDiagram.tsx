import { MotionProvider } from '@litetok/notebook-react/motion';
import { cn } from '@litetok/ui/lib/utils';
import * as m from 'motion/react-m';
import { useSyncExternalStore } from 'react';

const subscribe = () => () => {};
const useHydrated = () =>
  useSyncExternalStore(
    subscribe,
    () => true,
    () => false,
  );

export type EstimateDiagramProps = {
  columns: 2 | 4;
};

const featureCount = 26;
const heights = Array.from({ length: featureCount }, (_, i) => 8 + ((i * 37 + 11) % 41));
const weights = Array.from({ length: featureCount }, (_, i) => ((i * 53 + 7) % 47) - 18);
const bar = (i: number) => 18 + i * 5.2;

const box = { width: 170, height: 140 };
const pitch = { x: 230, y: 180 };
const ease = [0.22, 1, 0.36, 1] as const;

export function EstimateDiagram({ columns }: EstimateDiagramProps) {
  const hydrated = useHydrated();
  const makeStage = (title: string, note: string, i: number) => ({
    title,
    note,
    x: (i % columns) * pitch.x,
    y: 20 + Math.floor(i / columns) * pitch.y,
  });
  const text = makeStage('UTF-8 text', 'any length', 0);
  const scan = makeStage('one scan', '26 features', 1);
  const weighted = makeStage('weights', '104 B per tokenizer', 2);
  const estimate = makeStage('estimate', 'one dot product', 3);
  const stages = [text, scan, weighted, estimate] as const;

  const pairs = [
    [text, scan],
    [scan, weighted],
    [weighted, estimate],
  ] as const;
  const arrows = pairs.map(([from, to]) =>
    from.y === to.y
      ? `M${from.x + box.width + 8} ${from.y + box.height / 2}H${to.x - 8}`
      : `M${from.x + box.width / 2} ${from.y + box.height + 4}V${from.y + box.height + 14}H${to.x + box.width / 2}V${to.y - 6}`,
  );
  const marker = `estimate-arrow-${columns}`;

  return (
    <MotionProvider>
      <m.svg
        key={hydrated ? 'live' : 'ssr'}
        viewBox={`0 0 ${columns * pitch.x - (pitch.x - box.width)} ${(stages.length / columns) * pitch.y}`}
        role="img"
        aria-label="Text is scanned once into 26 feature counts, multiplied by the tokenizer's 26 weights, and summed into one estimated token count."
        initial={hydrated ? 'hidden' : false}
        whileInView="visible"
        viewport={{ once: true, amount: 0.35 }}
        className="h-auto w-full font-mono"
      >
        <defs>
          <marker id={marker} viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" orient="auto">
            <path d="M0 0L8 4L0 8z" className="fill-border-strong" />
          </marker>
        </defs>

        {stages.map((stage) => (
          <g key={stage.title} transform={`translate(${stage.x} ${stage.y})`}>
            <rect width={box.width} height={box.height} rx="12" className="fill-card stroke-border" />
            <text x="16" y="28" className="fill-foreground text-[16px]">
              {stage.title}
            </text>
            <text x="16" y="128" className="fill-subtle-foreground text-[12px]">
              {stage.note}
            </text>
          </g>
        ))}

        {arrows.map((d, i) => (
          <m.path
            key={d}
            d={d}
            fill="none"
            className="stroke-border-strong"
            strokeWidth="1.5"
            markerEnd={`url(#${marker})`}
            variants={{
              hidden: { pathLength: 0, opacity: 0 },
              visible: {
                pathLength: 1,
                opacity: 1,
                transition: { duration: 0.28, delay: 0.08 + i * 0.22, ease },
              },
            }}
          />
        ))}

        <g transform={`translate(${text.x + 16} ${text.y + 64})`} className="text-[14px]">
          <text y="0" className="fill-chart-2">
            Hello,<tspan className="fill-chart-3"> world</tspan>
            <tspan className="fill-muted-foreground">!</tspan>
          </text>
          <text y="22" className="fill-chart-4">
            こんにちは
          </text>
          <text y="44" className="fill-chart-5">
            fn<tspan className="fill-muted-foreground"> main</tspan>() {'{}'}
          </text>
        </g>

        <g transform={`translate(${scan.x} ${scan.y})`}>
          {heights.map((h, i) => (
            <m.rect
              key={i}
              x={bar(i) - 2}
              y={110 - h}
              width="3.2"
              height={h}
              rx="1"
              className="fill-chart-2"
              style={{ transformBox: 'fill-box', transformOrigin: 'bottom' }}
              variants={{
                hidden: { scaleY: 0 },
                visible: {
                  scaleY: 1,
                  transition: { duration: 0.25, delay: 0.18 + i * 0.01, ease },
                },
              }}
            />
          ))}
        </g>

        <g transform={`translate(${weighted.x} ${weighted.y})`}>
          <line x1="14" y1="84" x2="156" y2="84" className="stroke-border" />
          {weights.map((w, i) => (
            <m.rect
              key={i}
              x={bar(i) - 2}
              y={w > 0 ? 84 - w : 84}
              width="3.2"
              height={Math.abs(w) || 1}
              rx="1"
              className={cn(w > 0 ? 'fill-primary' : 'fill-chart-4')}
              style={{ transformBox: 'fill-box', transformOrigin: w > 0 ? 'bottom' : 'top' }}
              variants={{
                hidden: { scaleY: 0 },
                visible: {
                  scaleY: 1,
                  transition: { duration: 0.25, delay: 0.42 + i * 0.01, ease },
                },
              }}
            />
          ))}
        </g>

        <g transform={`translate(${estimate.x} ${estimate.y})`}>
          <m.g
            variants={{
              hidden: { opacity: 0, y: 4 },
              visible: {
                opacity: 1,
                y: 0,
                transition: { duration: 0.28, delay: 0.68, ease },
              },
            }}
          >
            <text x="16" y="78" className="fill-muted-foreground text-[15px]">
              Σ fᵢ · wᵢ
            </text>
            <text x="16" y="104" className="fill-primary text-[26px]">
              ≈ tokens
            </text>
          </m.g>
        </g>
      </m.svg>
    </MotionProvider>
  );
}
