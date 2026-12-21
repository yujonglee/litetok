import { MotionProvider } from '@stopdividingbyfour/ui/lib/motion';
import { cn } from '@stopdividingbyfour/ui/lib/utils';
import type { SVGMotionProps } from 'motion/react';
import * as m from 'motion/react-m';
import {
  Children,
  createContext,
  Fragment,
  isValidElement,
  useContext,
  useId,
  useSyncExternalStore,
  type ComponentProps,
  type ReactNode,
} from 'react';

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

export interface DiagramNodeDescriptor {
  readonly id: string;
  readonly x?: number;
  readonly y?: number;
  readonly width?: number;
  readonly height?: number;
}

export interface PositionedDiagramNode {
  readonly id: string;
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

export interface DiagramLayout {
  readonly nodes: readonly PositionedDiagramNode[];
  readonly byId: ReadonlyMap<string, PositionedDiagramNode>;
  readonly width: number;
  readonly height: number;
  readonly box: DiagramBox;
}

const DEFAULT_BOX: DiagramBox = { width: 170, height: 140 };
const DEFAULT_PITCH: DiagramPitch = { x: 230, y: 180 };

export function layoutNodes(
  descriptors: readonly DiagramNodeDescriptor[],
  options: {
    readonly columns: number;
    readonly box?: DiagramBox;
    readonly pitch?: DiagramPitch;
    readonly topPadding?: number;
  },
): DiagramLayout {
  const box = options.box ?? DEFAULT_BOX;
  const pitch = options.pitch ?? DEFAULT_PITCH;
  const topPadding = options.topPadding ?? 20;
  const columns = Math.max(1, options.columns);
  const rows = Math.max(1, Math.ceil(descriptors.length / columns));

  const nodes: PositionedDiagramNode[] = descriptors.map((descriptor, index) => ({
    id: descriptor.id,
    x: descriptor.x ?? (index % columns) * pitch.x,
    y: descriptor.y ?? topPadding + Math.floor(index / columns) * pitch.y,
    width: descriptor.width ?? box.width,
    height: descriptor.height ?? box.height,
  }));

  const byId = new Map(nodes.map((node) => [node.id, node]));
  const gridWidth = columns * pitch.x - (pitch.x - box.width);
  const gridHeight = rows * pitch.y;
  const maxRight = nodes.reduce((max, node) => Math.max(max, node.x + node.width), gridWidth);
  const maxBottom = nodes.reduce((max, node) => Math.max(max, node.y + node.height + topPadding), gridHeight);

  return { nodes, byId, width: maxRight, height: maxBottom, box };
}

export function connectorPath(from: PositionedDiagramNode, to: PositionedDiagramNode): string {
  if (from.y === to.y) {
    return `M${from.x + from.width + 8} ${from.y + from.height / 2}H${to.x - 8}`;
  }
  return `M${from.x + from.width / 2} ${from.y + from.height + 4}V${from.y + from.height + 14}H${to.x + to.width / 2}V${to.y - 6}`;
}

interface DiagramContextValue {
  readonly layout: DiagramLayout;
  readonly markerId: string;
}

const DiagramContext = createContext<DiagramContextValue | null>(null);
const DiagramNodeContext = createContext<PositionedDiagramNode | null>(null);

function useDiagramContext() {
  const ctx = useContext(DiagramContext);
  if (!ctx) throw new Error('Diagram subcomponents must be rendered inside <Diagram.Root>.');
  return ctx;
}

function collectNodes(children: ReactNode): DiagramNodeDescriptor[] {
  const result: DiagramNodeDescriptor[] = [];
  Children.forEach(children, (child) => {
    if (!isValidElement(child)) return;
    if (child.type === Fragment) {
      result.push(...collectNodes((child.props as { children?: ReactNode }).children));
      return;
    }
    if (child.type === Node) {
      const props = child.props as DiagramNodeProps;
      result.push({
        id: props.id,
        x: props.x,
        y: props.y,
        width: props.width,
        height: props.height,
      });
    }
  });
  return result;
}

export type DiagramRootProps = Omit<SVGMotionProps<SVGSVGElement>, 'children'> & {
  columns?: number;
  box?: DiagramBox;
  pitch?: DiagramPitch;
  topPadding?: number;
  label: string;
  children?: ReactNode;
};

export function Root({ columns = 4, box, pitch, topPadding, label, className, children, ...props }: DiagramRootProps) {
  const hydrated = useHydrated();
  const markerId = `diagram-arrow-${useId().replace(/:/g, '')}`;
  const layout = layoutNodes(collectNodes(children), { columns, box, pitch, topPadding });

  return (
    <MotionProvider>
      <DiagramContext.Provider value={{ layout, markerId }}>
        <m.svg
          data-slot="diagram"
          key={hydrated ? 'live' : 'ssr'}
          viewBox={`0 0 ${layout.width} ${layout.height}`}
          role="img"
          aria-label={label}
          initial={hydrated ? 'hidden' : false}
          whileInView="visible"
          viewport={{ once: true, amount: 0.35 }}
          className={cn('h-auto w-full font-mono', className)}
          {...props}
        >
          <defs>
            <marker id={markerId} viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" orient="auto">
              <path d="M0 0L8 4L0 8z" className="fill-border-strong" />
            </marker>
          </defs>
          {children}
        </m.svg>
      </DiagramContext.Provider>
    </MotionProvider>
  );
}

export type DiagramNodeProps = ComponentProps<'g'> & {
  id: string;
  x?: number;
  y?: number;
  width?: number;
  height?: number;
  radius?: number;
};

export function Node({ id, x, y, width, height, radius = 12, className, children, ...props }: DiagramNodeProps) {
  const { layout } = useDiagramContext();
  const positioned = layout.byId.get(id) ?? {
    id,
    x: x ?? 0,
    y: y ?? 0,
    width: width ?? layout.box.width,
    height: height ?? layout.box.height,
  };

  return (
    <DiagramNodeContext.Provider value={positioned}>
      <g
        data-slot="diagram-node"
        data-node-id={id}
        transform={`translate(${positioned.x} ${positioned.y})`}
        className={className}
        {...props}
      >
        <rect
          data-slot="diagram-node-frame"
          width={positioned.width}
          height={positioned.height}
          rx={radius}
          className="fill-card stroke-border"
        />
        {children}
      </g>
    </DiagramNodeContext.Provider>
  );
}

export type DiagramNodeTitleProps = ComponentProps<'text'>;

export function NodeTitle({ x = 16, y = 28, className, ...props }: DiagramNodeTitleProps) {
  return (
    <text
      data-slot="diagram-node-title"
      x={x}
      y={y}
      className={cn('fill-foreground text-[16px]', className)}
      {...props}
    />
  );
}

export type DiagramNodeContentProps = ComponentProps<'g'>;

export function NodeContent({ className, ...props }: DiagramNodeContentProps) {
  return <g data-slot="diagram-node-content" className={className} {...props} />;
}

export type DiagramNodeNoteProps = ComponentProps<'text'>;

export function NodeNote({ x = 16, y, className, ...props }: DiagramNodeNoteProps) {
  const node = useContext(DiagramNodeContext);
  const resolvedY = y ?? (node ? node.height - 12 : DEFAULT_BOX.height - 12);
  return (
    <text
      data-slot="diagram-node-note"
      x={x}
      y={resolvedY}
      className={cn('fill-muted-foreground text-[12px]', className)}
      {...props}
    />
  );
}

export type DiagramEdgeProps = Omit<SVGMotionProps<SVGPathElement>, 'd'> & {
  from: string;
  to: string;
  delay?: number;
};

export function Edge({ from, to, delay = 0.08, className, ...props }: DiagramEdgeProps) {
  const { layout, markerId } = useDiagramContext();
  const source = layout.byId.get(from);
  const target = layout.byId.get(to);
  if (!source || !target) return null;

  return (
    <m.path
      data-slot="diagram-edge"
      data-from={from}
      data-to={to}
      d={connectorPath(source, target)}
      fill="none"
      className={cn('stroke-border-strong', className)}
      strokeWidth="1.5"
      markerEnd={`url(#${markerId})`}
      variants={{
        hidden: { pathLength: 0, opacity: 0 },
        visible: {
          pathLength: 1,
          opacity: 1,
          transition: { duration: 0.28, delay, ease: DIAGRAM_EASE },
        },
      }}
      {...props}
    />
  );
}

export type DiagramFlowProps = {
  delayStart?: number;
  delayStep?: number;
};

export function Flow({ delayStart = 0.08, delayStep = 0.22 }: DiagramFlowProps) {
  const { layout } = useDiagramContext();
  return (
    <g data-slot="diagram-flow">
      {layout.nodes.slice(0, -1).map((from, index) => {
        const to = layout.nodes[index + 1];
        if (!to) return null;
        return <Edge key={`${from.id}-${to.id}`} from={from.id} to={to.id} delay={delayStart + index * delayStep} />;
      })}
    </g>
  );
}
