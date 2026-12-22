import { stagger, type SVGMotionProps } from "motion/react"
import * as m from "motion/react-m"
import {
  Children,
  cloneElement,
  createContext,
  Fragment,
  isValidElement,
  useContext,
  useId,
  type ComponentProps,
  type ReactNode,
} from "react"
import { easeOut, MotionProvider, useHydrated } from "../lib/motion"
import { cn, cva, type VariantProps } from "../lib/utils"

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

export interface ConnectorGeometry {
  readonly d: string
  readonly labelX: number
  readonly labelY: number
}

const DEFAULT_BOX: DiagramBox = { width: 170, height: 140 }
const DEFAULT_PITCH: DiagramPitch = { x: 230, y: 180 }
const DEFAULT_TIMING: DiagramTiming = {
  start: 0.08,
  step: 0.22,
  contentOffset: 0.12,
}

type EdgeTone = "default" | "accent" | "muted"

const EDGE_MARKER_FILLS: Record<EdgeTone, string> = {
  default: "fill-muted-foreground",
  accent: "fill-primary",
  muted: "fill-border",
}

function edgeMarkerId(markerId: string, tone: EdgeTone): string {
  return tone === "default" ? markerId : `${markerId}-${tone}`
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

export function connectorGeometry(
  from: PositionedDiagramNode,
  to: PositionedDiagramNode
): ConnectorGeometry {
  const fromCx = from.x + from.width / 2
  const toCx = to.x + to.width / 2
  const fromCy = from.y + from.height / 2

  if (from.y === to.y) {
    if (to.x >= from.x) {
      const x1 = from.x + from.width + 8
      const x2 = to.x - 8
      return {
        d: `M${x1} ${fromCy}H${x2}`,
        labelX: (x1 + x2) / 2,
        labelY: fromCy - 8,
      }
    }
    const x1 = from.x - 8
    const x2 = to.x + to.width + 8
    return {
      d: `M${x1} ${fromCy}H${x2}`,
      labelX: (x1 + x2) / 2,
      labelY: fromCy - 8,
    }
  }

  if (fromCx === toCx) {
    if (to.y > from.y) {
      const y1 = from.y + from.height + 6
      const y2 = to.y - 6
      return {
        d: `M${fromCx} ${y1}V${y2}`,
        labelX: fromCx + 8,
        labelY: (y1 + y2) / 2,
      }
    }
    const y1 = from.y - 6
    const y2 = to.y + to.height + 6
    return {
      d: `M${fromCx} ${y1}V${y2}`,
      labelX: fromCx + 8,
      labelY: (y1 + y2) / 2,
    }
  }

  if (to.y > from.y) {
    const gap = to.y - (from.y + from.height)
    const midY = from.y + from.height + Math.max(10, Math.round(gap / 2))
    return {
      d: `M${fromCx} ${from.y + from.height + 4}V${midY}H${toCx}V${to.y - 6}`,
      labelX: (fromCx + toCx) / 2,
      labelY: midY - 6,
    }
  }

  const gap = from.y - (to.y + to.height)
  const midY = from.y - Math.max(10, Math.round(gap / 2))
  return {
    d: `M${fromCx} ${from.y - 4}V${midY}H${toCx}V${to.y + to.height + 6}`,
    labelX: (fromCx + toCx) / 2,
    labelY: midY - 6,
  }
}

export function connectorPath(
  from: PositionedDiagramNode,
  to: PositionedDiagramNode
): string {
  return connectorGeometry(from, to).d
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

export type DiagramGroupProps = ComponentProps<"g">

export function Group({ className, ...props }: DiagramGroupProps) {
  return <g data-slot="diagram-group" className={className} {...props} />
}

function collectNodes(children: ReactNode): DiagramNodeDescriptor[] {
  const result: DiagramNodeDescriptor[] = []
  Children.forEach(children, (child) => {
    if (!isValidElement(child)) return
    if (child.type === Fragment || child.type === Group) {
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
  nodes?: readonly DiagramNodeDescriptor[]
  label: string
  children?: ReactNode
}

export function Root({
  columns = 4,
  box,
  pitch,
  topPadding,
  timing: timingProp,
  nodes: explicitNodes,
  label,
  className,
  children,
  ...props
}: DiagramRootProps) {
  const hydrated = useHydrated()
  const markerId = `diagram-arrow-${useId().replace(/:/g, "")}`
  const layout = layoutNodes(explicitNodes ?? collectNodes(children), {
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
            {(Object.entries(EDGE_MARKER_FILLS) as [EdgeTone, string][]).map(
              ([tone, fillClass]) => (
                <marker
                  key={tone}
                  id={edgeMarkerId(markerId, tone)}
                  viewBox="0 0 8 8"
                  refX="7"
                  refY="4"
                  markerWidth="8"
                  markerHeight="8"
                  orient="auto"
                >
                  <path d="M0 0L8 4L0 8z" className={fillClass} />
                </marker>
              )
            )}
          </defs>
          {children}
        </m.svg>
      </DiagramContext.Provider>
    </MotionProvider>
  )
}

export const nodeFrameVariants = cva("transition-colors", {
  variants: {
    tone: {
      default: "fill-card stroke-border",
      accent: "fill-card stroke-primary",
      muted: "fill-muted stroke-border",
      dashed: "fill-card stroke-border [stroke-dasharray:4_3]",
    },
  },
  defaultVariants: {
    tone: "default",
  },
})

export type DiagramNodeFrameProps = ComponentProps<"rect"> &
  VariantProps<typeof nodeFrameVariants>

export function NodeFrame({
  width,
  height,
  rx = 12,
  tone = "default",
  className,
  ...props
}: DiagramNodeFrameProps) {
  const node = useContext(DiagramNodeContext)
  return (
    <rect
      data-slot="diagram-node-frame"
      data-tone={tone ?? "default"}
      width={width ?? node?.width ?? DEFAULT_BOX.width}
      height={height ?? node?.height ?? DEFAULT_BOX.height}
      rx={rx}
      className={cn(nodeFrameVariants({ tone }), className)}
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
  tone?: DiagramNodeFrameProps["tone"]
  frame?: ReactNode
}

export function Node({
  id,
  x,
  y,
  width,
  height,
  radius = 12,
  tone,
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
        {frame !== undefined ? frame : <NodeFrame rx={radius} tone={tone} />}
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

export type DiagramRevealProps = SVGMotionProps<SVGGElement> & {
  y?: number
  duration?: number
  delay?: number
}

export function Reveal({
  y = 4,
  duration = 0.28,
  delay,
  variants,
  className,
  ...props
}: DiagramRevealProps) {
  const resolvedVariants = variants ?? {
    hidden: { opacity: 0, y },
    visible: {
      opacity: 1,
      y: 0,
      transition: {
        duration,
        ...(delay !== undefined ? { delay } : {}),
        ease: easeOut,
      },
    },
  }

  return (
    <m.g
      data-slot="diagram-reveal"
      variants={resolvedVariants}
      className={className}
      {...props}
    />
  )
}

export type DiagramBarsProps = Omit<
  ComponentProps<"g">,
  "children" | "values"
> & {
  values: readonly number[]
  x?: number
  baseline?: number
  step?: number
  barWidth?: number
  radius?: number
  minHeight?: number
  showBaseline?: boolean
  baselineClassName?: string
  barClassName?: string | ((value: number, index: number) => string)
  duration?: number
}

export function Bars({
  values,
  x = 16,
  baseline = 110,
  step = 5.2,
  barWidth = 3.2,
  radius = 1,
  minHeight = 1,
  showBaseline = false,
  baselineClassName,
  barClassName = "fill-primary",
  duration = 0.25,
  className,
  ...props
}: DiagramBarsProps) {
  const node = useContext(DiagramNodeContext)
  const nodeWidth = node?.width ?? DEFAULT_BOX.width
  const barVariants = {
    hidden: { scaleY: 0 },
    visible: {
      scaleY: 1,
      transition: { duration, ease: easeOut },
    },
  }

  return (
    <g data-slot="diagram-bars" className={className} {...props}>
      {showBaseline && (
        <line
          data-slot="diagram-bars-baseline"
          x1={Math.max(0, x - 2)}
          y1={baseline}
          x2={Math.max(x, nodeWidth - x + 2)}
          y2={baseline}
          className={cn("stroke-border", baselineClassName)}
        />
      )}
      {values.map((value, index) => {
        const positive = value >= 0
        const height = Math.max(minHeight, Math.abs(value))
        const resolvedBarClass =
          typeof barClassName === "function"
            ? barClassName(value, index)
            : barClassName
        return (
          <m.rect
            key={index}
            data-slot="diagram-bar"
            x={x + index * step}
            y={positive ? baseline - height : baseline}
            width={barWidth}
            height={height}
            rx={radius}
            className={resolvedBarClass}
            style={{
              transformBox: "fill-box",
              transformOrigin: positive ? "bottom" : "top",
            }}
            variants={barVariants}
          />
        )
      })}
    </g>
  )
}

export type DiagramTextStackProps = ComponentProps<"g"> & {
  x?: number
  y?: number
  lineHeight?: number
}

export function TextStack({
  x = 16,
  y = 64,
  lineHeight = 22,
  transform,
  className,
  children,
  ...props
}: DiagramTextStackProps) {
  let lineIndex = 0
  const positioned = Children.map(children, (child) => {
    if (child === null || child === undefined || typeof child === "boolean") {
      return null
    }
    const currentY = lineIndex * lineHeight
    lineIndex += 1
    if (isValidElement<{ y?: number | string }>(child)) {
      return cloneElement(child, {
        y: child.props.y ?? currentY,
      })
    }
    return <text y={currentY}>{child}</text>
  })

  return (
    <g
      data-slot="diagram-text-stack"
      transform={transform ?? `translate(${x} ${y})`}
      className={className}
      {...props}
    >
      {positioned}
    </g>
  )
}

export const edgeVariants = cva("fill-none", {
  variants: {
    tone: {
      default: "stroke-muted-foreground",
      accent: "stroke-primary",
      muted: "stroke-border",
    },
    line: {
      solid: "",
      dashed: "[stroke-dasharray:4_3]",
    },
  },
  defaultVariants: {
    tone: "default",
    line: "solid",
  },
})

export type DiagramEdgeLabelProps = SVGMotionProps<SVGTextElement> & {
  delay?: number
}

export function EdgeLabel({
  delay = 0,
  variants,
  className,
  ...props
}: DiagramEdgeLabelProps) {
  const resolvedVariants = variants ?? {
    hidden: { opacity: 0 },
    visible: {
      opacity: 1,
      transition: { duration: 0.22, delay, ease: easeOut },
    },
  }

  return (
    <m.text
      data-slot="diagram-edge-label"
      textAnchor="middle"
      variants={resolvedVariants}
      className={cn("fill-muted-foreground text-[11px]", className)}
      {...props}
    />
  )
}

export type DiagramEdgeProps = SVGMotionProps<SVGPathElement> &
  VariantProps<typeof edgeVariants> & {
    from: string
    to: string
    delay?: number
    label?: ReactNode
    labelProps?: DiagramEdgeLabelProps
  }

export function Edge({
  from,
  to,
  d,
  delay,
  tone = "default",
  line = "solid",
  markerEnd,
  variants,
  label,
  labelProps,
  className,
  ...props
}: DiagramEdgeProps) {
  const { layout, markerId, timing } = useDiagram()
  const source = layout.byId.get(from)
  const target = layout.byId.get(to)
  if (!source || !target) return null

  const geo = connectorGeometry(source, target)
  const resolvedDelay = delay ?? timing.start + source.index * timing.step
  const resolvedTone: EdgeTone = tone ?? "default"
  const resolvedMarker =
    markerEnd ?? `url(#${edgeMarkerId(markerId, resolvedTone)})`
  const resolvedVariants = variants ?? {
    hidden: { pathLength: 0, opacity: 0 },
    visible: {
      pathLength: 1,
      opacity: 1,
      transition: { duration: 0.28, delay: resolvedDelay, ease: easeOut },
    },
  }

  const path = (
    <m.path
      data-slot="diagram-edge"
      data-from={from}
      data-to={to}
      data-tone={resolvedTone}
      data-line={line ?? "solid"}
      d={d ?? geo.d}
      className={cn(edgeVariants({ tone, line }), className)}
      strokeWidth="1.5"
      markerEnd={resolvedMarker}
      variants={resolvedVariants}
      {...props}
    />
  )

  if (label === undefined) return path

  return (
    <g data-slot="diagram-edge-group" data-from={from} data-to={to}>
      {path}
      <EdgeLabel
        x={geo.labelX}
        y={geo.labelY}
        delay={resolvedDelay + 0.08}
        {...labelProps}
      >
        {label}
      </EdgeLabel>
    </g>
  )
}

export type DiagramFlowProps = ComponentProps<"g"> & {
  delayStart?: number
  delayStep?: number
  tone?: DiagramEdgeProps["tone"]
  line?: DiagramEdgeProps["line"]
}

export function Flow({
  delayStart,
  delayStep,
  tone,
  line,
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
            tone={tone}
            line={line}
            delay={start + index * step}
          />
        )
      })}
    </g>
  )
}
