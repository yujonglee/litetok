import { stagger, type SVGMotionProps } from "motion/react"
import * as m from "motion/react-m"
import {
  Children,
  createContext,
  Fragment,
  isValidElement,
  useContext,
  useId,
  type ComponentProps,
  type ReactNode,
} from "react"
import { easeOut, MotionProvider, useHydrated } from "../lib/motion"
import { cn } from "../lib/utils"

export interface DiagramBox {
  readonly width: number
  readonly height: number
}

export interface DiagramPitch {
  readonly x: number
  readonly y: number
}

export interface DiagramTiming {
  readonly start: number
  readonly step: number
  readonly contentOffset: number
}

export interface DiagramNodeDescriptor {
  readonly id: string
  readonly x?: number
  readonly y?: number
  readonly width?: number
  readonly height?: number
}

export interface PositionedDiagramNode {
  readonly id: string
  readonly index: number
  readonly x: number
  readonly y: number
  readonly width: number
  readonly height: number
}

export interface DiagramLayout {
  readonly nodes: readonly PositionedDiagramNode[]
  readonly byId: ReadonlyMap<string, PositionedDiagramNode>
  readonly width: number
  readonly height: number
  readonly box: DiagramBox
}

const DEFAULT_BOX: DiagramBox = { width: 170, height: 140 }
const DEFAULT_PITCH: DiagramPitch = { x: 230, y: 180 }
const DEFAULT_TIMING: DiagramTiming = {
  start: 0.08,
  step: 0.22,
  contentOffset: 0.12,
}

export function layoutNodes(
  descriptors: readonly DiagramNodeDescriptor[],
  options: {
    readonly columns: number
    readonly box?: DiagramBox
    readonly pitch?: DiagramPitch
    readonly topPadding?: number
  }
): DiagramLayout {
  const box = options.box ?? DEFAULT_BOX
  const pitch = options.pitch ?? DEFAULT_PITCH
  const topPadding = options.topPadding ?? 20
  const columns = Math.max(1, options.columns)
  const usedColumns = Math.min(columns, Math.max(1, descriptors.length))
  const rows = Math.max(1, Math.ceil(descriptors.length / columns))

  const nodes: PositionedDiagramNode[] = descriptors.map(
    (descriptor, index) => ({
      id: descriptor.id,
      index,
      x: descriptor.x ?? (index % columns) * pitch.x,
      y: descriptor.y ?? topPadding + Math.floor(index / columns) * pitch.y,
      width: descriptor.width ?? box.width,
      height: descriptor.height ?? box.height,
    })
  )

  const byId = new Map(nodes.map((node) => [node.id, node]))
  const gridWidth = usedColumns * pitch.x - (pitch.x - box.width)
  const gridHeight = rows * pitch.y
  const maxRight = nodes.reduce(
    (max, node) => Math.max(max, node.x + node.width),
    gridWidth
  )
  const maxBottom = nodes.reduce(
    (max, node) => Math.max(max, node.y + node.height + topPadding),
    gridHeight
  )

  return { nodes, byId, width: maxRight, height: maxBottom, box }
}

export function connectorPath(
  from: PositionedDiagramNode,
  to: PositionedDiagramNode
): string {
  const fromCx = from.x + from.width / 2
  const toCx = to.x + to.width / 2
  const fromCy = from.y + from.height / 2

  if (from.y === to.y) {
    if (to.x >= from.x) {
      return `M${from.x + from.width + 8} ${fromCy}H${to.x - 8}`
    }
    return `M${from.x - 8} ${fromCy}H${to.x + to.width + 8}`
  }

  if (fromCx === toCx) {
    if (to.y > from.y) {
      return `M${fromCx} ${from.y + from.height + 6}V${to.y - 6}`
    }
    return `M${fromCx} ${from.y - 6}V${to.y + to.height + 6}`
  }

  if (to.y > from.y) {
    const gap = to.y - (from.y + from.height)
    const midY = from.y + from.height + Math.max(10, Math.round(gap / 2))
    return `M${fromCx} ${from.y + from.height + 4}V${midY}H${toCx}V${to.y - 6}`
  }

  const gap = from.y - (to.y + to.height)
  const midY = from.y - Math.max(10, Math.round(gap / 2))
  return `M${fromCx} ${from.y - 4}V${midY}H${toCx}V${to.y + to.height + 6}`
}

export interface DiagramContextValue {
  readonly layout: DiagramLayout
  readonly markerId: string
  readonly timing: DiagramTiming
}

export interface DiagramNodeContextValue extends PositionedDiagramNode {
  readonly delay: number
}

const DiagramContext = createContext<DiagramContextValue | null>(null)
const DiagramNodeContext = createContext<DiagramNodeContextValue | null>(null)

export function useDiagram(): DiagramContextValue {
  const ctx = useContext(DiagramContext)
  if (!ctx) {
    throw new Error(
      "Diagram subcomponents must be rendered inside <Diagram.Root>."
    )
  }
  return ctx
}

export function useDiagramNode(): DiagramNodeContextValue | null {
  return useContext(DiagramNodeContext)
}

function collectNodes(children: ReactNode): DiagramNodeDescriptor[] {
  const result: DiagramNodeDescriptor[] = []
  Children.forEach(children, (child) => {
    if (!isValidElement(child)) return
    if (child.type === Fragment) {
      result.push(
        ...collectNodes((child.props as { children?: ReactNode }).children)
      )
      return
    }
    if (child.type === Node) {
      const props = child.props as DiagramNodeProps
      result.push({
        id: props.id,
        x: props.x,
        y: props.y,
        width: props.width,
        height: props.height,
      })
    }
  })
  return result
}

function resolveNodeDelay(index: number, timing: DiagramTiming): number {
  if (index <= 0) return 0
  return timing.start + (index - 1) * timing.step + timing.contentOffset
}

export type DiagramRootProps = Omit<
  SVGMotionProps<SVGSVGElement>,
  "children"
> & {
  columns?: number
  box?: DiagramBox
  pitch?: DiagramPitch
  topPadding?: number
  timing?: Partial<DiagramTiming>
  label: string
  children?: ReactNode
}

export function Root({
  columns = 4,
  box,
  pitch,
  topPadding,
  timing: timingProp,
  label,
  className,
  children,
  ...props
}: DiagramRootProps) {
  const hydrated = useHydrated()
  const markerId = `diagram-arrow-${useId().replace(/:/g, "")}`
  const layout = layoutNodes(collectNodes(children), {
    columns,
    box,
    pitch,
    topPadding,
  })
  const timing: DiagramTiming = {
    start: timingProp?.start ?? DEFAULT_TIMING.start,
    step: timingProp?.step ?? DEFAULT_TIMING.step,
    contentOffset: timingProp?.contentOffset ?? DEFAULT_TIMING.contentOffset,
  }

  return (
    <MotionProvider>
      <DiagramContext.Provider value={{ layout, markerId, timing }}>
        <m.svg
          data-slot="diagram"
          key={hydrated ? "live" : "ssr"}
          viewBox={`0 0 ${layout.width} ${layout.height}`}
          role="img"
          aria-label={label}
          initial={hydrated ? "hidden" : false}
          whileInView="visible"
          viewport={{ once: true, amount: 0.35 }}
          className={cn("h-auto w-full font-mono", className)}
          {...props}
        >
          <defs>
            <marker
              id={markerId}
              viewBox="0 0 8 8"
              refX="7"
              refY="4"
              markerWidth="8"
              markerHeight="8"
              orient="auto"
            >
              <path d="M0 0L8 4L0 8z" className="fill-border-strong" />
            </marker>
          </defs>
          {children}
        </m.svg>
      </DiagramContext.Provider>
    </MotionProvider>
  )
}

export type DiagramNodeFrameProps = ComponentProps<"rect">

export function NodeFrame({
  width,
  height,
  rx = 12,
  className,
  ...props
}: DiagramNodeFrameProps) {
  const node = useContext(DiagramNodeContext)
  return (
    <rect
      data-slot="diagram-node-frame"
      width={width ?? node?.width ?? DEFAULT_BOX.width}
      height={height ?? node?.height ?? DEFAULT_BOX.height}
      rx={rx}
      className={cn("fill-card stroke-border", className)}
      {...props}
    />
  )
}

export type DiagramNodeProps = ComponentProps<"g"> & {
  id: string
  x?: number
  y?: number
  width?: number
  height?: number
  radius?: number
  frame?: ReactNode
}

export function Node({
  id,
  x,
  y,
  width,
  height,
  radius = 12,
  frame,
  className,
  children,
  ...props
}: DiagramNodeProps) {
  const { layout, timing } = useDiagram()
  const positioned = layout.byId.get(id) ?? {
    id,
    index: 0,
    x: x ?? 0,
    y: y ?? 0,
    width: width ?? layout.box.width,
    height: height ?? layout.box.height,
  }
  const value: DiagramNodeContextValue = {
    ...positioned,
    delay: resolveNodeDelay(positioned.index, timing),
  }

  return (
    <DiagramNodeContext.Provider value={value}>
      <g
        data-slot="diagram-node"
        data-node-id={id}
        transform={`translate(${positioned.x} ${positioned.y})`}
        className={className}
        {...props}
      >
        {frame !== undefined ? frame : <NodeFrame rx={radius} />}
        {children}
      </g>
    </DiagramNodeContext.Provider>
  )
}

export type DiagramNodeTitleProps = ComponentProps<"text">

export function NodeTitle({
  x = 16,
  y = 28,
  className,
  ...props
}: DiagramNodeTitleProps) {
  return (
    <text
      data-slot="diagram-node-title"
      x={x}
      y={y}
      className={cn("fill-foreground text-[16px]", className)}
      {...props}
    />
  )
}

export type DiagramNodeContentProps = SVGMotionProps<SVGGElement> & {
  delay?: number
  stagger?: number
}

export function NodeContent({
  delay,
  stagger: staggerStep,
  variants,
  className,
  ...props
}: DiagramNodeContentProps) {
  const node = useContext(DiagramNodeContext)
  const resolvedDelay = delay ?? node?.delay ?? 0
  const resolvedVariants =
    variants ??
    ({
      hidden: {},
      visible: {
        transition: {
          delayChildren:
            staggerStep !== undefined
              ? stagger(staggerStep, { startDelay: resolvedDelay })
              : resolvedDelay,
        },
      },
    } as const)

  return (
    <m.g
      data-slot="diagram-node-content"
      variants={resolvedVariants}
      className={className}
      {...props}
    />
  )
}

export type DiagramNodeNoteProps = ComponentProps<"text">

export function NodeNote({
  x = 16,
  y,
  className,
  ...props
}: DiagramNodeNoteProps) {
  const node = useContext(DiagramNodeContext)
  const resolvedY = y ?? (node ? node.height - 12 : DEFAULT_BOX.height - 12)
  return (
    <text
      data-slot="diagram-node-note"
      x={x}
      y={resolvedY}
      className={cn("fill-muted-foreground text-[12px]", className)}
      {...props}
    />
  )
}

export type DiagramEdgeProps = SVGMotionProps<SVGPathElement> & {
  from: string
  to: string
  delay?: number
}

export function Edge({
  from,
  to,
  d,
  delay,
  markerEnd,
  variants,
  className,
  ...props
}: DiagramEdgeProps) {
  const { layout, markerId, timing } = useDiagram()
  const source = layout.byId.get(from)
  const target = layout.byId.get(to)
  if (!source || !target) return null

  const resolvedDelay = delay ?? timing.start + source.index * timing.step
  const resolvedVariants = variants ?? {
    hidden: { pathLength: 0, opacity: 0 },
    visible: {
      pathLength: 1,
      opacity: 1,
      transition: { duration: 0.28, delay: resolvedDelay, ease: easeOut },
    },
  }

  return (
    <m.path
      data-slot="diagram-edge"
      data-from={from}
      data-to={to}
      d={d ?? connectorPath(source, target)}
      fill="none"
      className={cn("stroke-border-strong", className)}
      strokeWidth="1.5"
      markerEnd={markerEnd ?? `url(#${markerId})`}
      variants={resolvedVariants}
      {...props}
    />
  )
}

export type DiagramFlowProps = ComponentProps<"g"> & {
  delayStart?: number
  delayStep?: number
}

export function Flow({
  delayStart,
  delayStep,
  className,
  ...props
}: DiagramFlowProps) {
  const { layout, timing } = useDiagram()
  const start = delayStart ?? timing.start
  const step = delayStep ?? timing.step
  return (
    <g data-slot="diagram-flow" className={className} {...props}>
      {layout.nodes.slice(0, -1).map((from, index) => {
        const to = layout.nodes[index + 1]
        if (!to) return null
        return (
          <Edge
            key={`${from.id}-${to.id}`}
            from={from.id}
            to={to.id}
            delay={start + index * step}
          />
        )
      })}
    </g>
  )
}
