import { MotionProvider } from '@litetok/ui/lib/motion';
import { cn } from '@litetok/ui/lib/utils';
import * as m from 'motion/react-m';
import { createContext, useContext, useId, useSyncExternalStore, type ReactNode } from 'react';

const subscribe = () => () => {};
const useHydrated = () =>
  useSyncExternalStore(
    subscribe,
    () => true,
    () => false,
  );

export const DIAGRAM_EASE = [0.22, 1, 0.36, 1] as const;

export interface DiagramBox {
  readonly width: number;
  readonly height: number;
}

export interface DiagramPitch {
  readonly x: number;
  readonly y: number;
}

export interface DiagramStageSpec {
  readonly id: string;
  readonly title: string;
  readonly note?: string;
}

export interface PositionedStage extends DiagramStageSpec {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

export interface StageLayout {
  readonly stages: readonly PositionedStage[];
  readonly width: number;
  readonly height: number;
  readonly box: DiagramBox;
}

const DEFAULT_BOX: DiagramBox = { width: 170, height: 140 };
const DEFAULT_PITCH: DiagramPitch = { x: 230, y: 180 };

export function layoutStages(
  specs: readonly DiagramStageSpec[],
  options: {
    readonly columns: number;
    readonly box?: DiagramBox;
    readonly pitch?: DiagramPitch;
    readonly topPadding?: number;
  },
): StageLayout {
  const box = options.box ?? DEFAULT_BOX;
  const pitch = options.pitch ?? DEFAULT_PITCH;
  const topPadding = options.topPadding ?? 20;
  const rows = Math.ceil(specs.length / options.columns);
  const stages: PositionedStage[] = specs.map((spec, index) => ({
    ...spec,
    x: (index % options.columns) * pitch.x,
    y: topPadding + Math.floor(index / options.columns) * pitch.y,
    width: box.width,
    height: box.height,
  }));
  const width = options.columns * pitch.x - (pitch.x - box.width);
  const height = rows * pitch.y;
  return { stages, width, height, box };
}

export function connectorPath(from: PositionedStage, to: PositionedStage): string {
  if (from.y === to.y) {
    return `M${from.x + from.width + 8} ${from.y + from.height / 2}H${to.x - 8}`;
  }
  return `M${from.x + from.width / 2} ${from.y + from.height + 4}V${from.y + from.height + 14}H${to.x + to.width / 2}V${to.y - 6}`;
}

const DiagramMarkerContext = createContext<string>('diagram-arrow');

export interface DiagramCanvasProps {
  readonly width: number;
  readonly height: number;
  readonly label: string;
  readonly className?: string;
  readonly children: ReactNode;
}

export function DiagramCanvas({ width, height, label, className, children }: DiagramCanvasProps) {
  const hydrated = useHydrated();
  const markerId = `diagram-arrow-${useId().replace(/:/g, '')}`;

  return (
    <MotionProvider>
      <DiagramMarkerContext.Provider value={markerId}>
        <m.svg
          data-slot="diagram-output"
          key={hydrated ? 'live' : 'ssr'}
          viewBox={`0 0 ${width} ${height}`}
          role="img"
          aria-label={label}
          initial={hydrated ? 'hidden' : false}
          whileInView="visible"
          viewport={{ once: true, amount: 0.35 }}
          className={cn('h-auto w-full font-mono', className)}
        >
          <defs>
            <marker id={markerId} viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" orient="auto">
              <path d="M0 0L8 4L0 8z" className="fill-border-strong" />
            </marker>
          </defs>
          {children}
        </m.svg>
      </DiagramMarkerContext.Provider>
    </MotionProvider>
  );
}

export interface DiagramStageProps {
  readonly stage: PositionedStage;
  readonly children?: ReactNode;
}

export function DiagramStage({ stage, children }: DiagramStageProps) {
  return (
    <g transform={`translate(${stage.x} ${stage.y})`}>
      <rect width={stage.width} height={stage.height} rx="12" className="fill-card stroke-border" />
      <text x="16" y="28" className="fill-foreground text-[16px]">
        {stage.title}
      </text>
      {stage.note !== undefined && (
        <text x="16" y={stage.height - 12} className="fill-muted-foreground text-[12px]">
          {stage.note}
        </text>
      )}
      {children}
    </g>
  );
}

export interface DiagramArrowsProps {
  readonly pairs: readonly (readonly [PositionedStage, PositionedStage])[];
  readonly delayStart?: number;
  readonly delayStep?: number;
}

export function DiagramArrows({ pairs, delayStart = 0.08, delayStep = 0.22 }: DiagramArrowsProps) {
  const markerId = useContext(DiagramMarkerContext);
  return (
    <>
      {pairs.map(([from, to], index) => {
        const d = connectorPath(from, to);
        return (
          <m.path
            key={`${from.id}-${to.id}`}
            d={d}
            fill="none"
            className="stroke-border-strong"
            strokeWidth="1.5"
            markerEnd={`url(#${markerId})`}
            variants={{
              hidden: { pathLength: 0, opacity: 0 },
              visible: {
                pathLength: 1,
                opacity: 1,
                transition: { duration: 0.28, delay: delayStart + index * delayStep, ease: DIAGRAM_EASE },
              },
            }}
          />
        );
      })}
    </>
  );
}
