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

const SIZES = {
  regular: { box: { width: 170, height: 140 }, pitch: { x: 230, y: 180 } },
  tall: { box: { width: 170, height: 176 }, pitch: { x: 230, y: 216 } },
} as const satisfies Record<string, { box: DiagramBox; pitch: DiagramPitch }>

export type DiagramSize = keyof typeof SIZES

const { box: DEFAULT_BOX, pitch: DEFAULT_PITCH } = SIZES.regular
const INSET = 16
const DEFAULT_TIMING: DiagramTiming = {
  start: 0.08,
  step: 0.22,
  contentOffset: 0.12,
}

/** Fill for text and marks. `primary` is the subject and `baseline` is what it is compared with. */
export const toneVariants = cva("", {
  variants: {
    tone: {
      default: "fill-foreground",
      muted: "fill-muted-foreground",
      primary: "fill-primary",
      baseline: "fill-chart-3",
      "series-1": "fill-chart-2",
      "series-2": "fill-chart-4",
    },
  },
})

export type DiagramTone = NonNullable<VariantProps<typeof toneVariants>["tone"]>

const textVariants = cva("", {
  variants: {
    size: {
      label: "text-[12px]",
      body: "text-[14px]",
      value: "text-[26px]",
    },
  },
})

export type DiagramTextSize = NonNullable<
  VariantProps<typeof textVariants>["size"]
>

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

type DiagramCanvasProps = Omit<SVGMotionProps<SVGSVGElement>, "children"> & {
  columns?: number
  size?: DiagramSize
  box?: DiagramBox
  pitch?: DiagramPitch
  topPadding?: number
  timing?: Partial<DiagramTiming>
  nodes?: readonly DiagramNodeDescriptor[]
  label: string
  children?: ReactNode
}

export type DiagramRootProps = Omit<DiagramCanvasProps, "columns"> & {
  /** Nodes per row. Defaults to two on narrow screens and four from `sm` up. */
  columns?: number
}

export function Root({ columns, ...props }: DiagramRootProps) {
  if (columns !== undefined) return <Canvas columns={columns} {...props} />
  return (
    <>
      <div className="sm:hidden">
        <Canvas columns={2} {...props} />
      </div>
      <div className="max-sm:hidden">
        <Canvas columns={4} {...props} />
      </div>
    </>
  )
}

function Canvas({
  columns = 4,
  size = "regular",
  box = SIZES[size].box,
  pitch = SIZES[size].pitch,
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

export type DiagramNodeProps = Omit<ComponentProps<"g">, "title"> & {
  id: string
  title?: ReactNode
  note?: ReactNode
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
  title,
  note,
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
        {title !== undefined && <NodeTitle>{title}</NodeTitle>}
        {children}
        {note !== undefined && <NodeNote>{note}</NodeNote>}
      </g>
    </DiagramNodeContext.Provider>
  )
}

export type DiagramNodeTitleProps = ComponentProps<"text">

export function NodeTitle({
  x = INSET,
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
  x = INSET,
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
      className={cn(
        toneVariants({ tone: "muted" }),
        textVariants({ size: "label" }),
        className
      )}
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
  tone?: DiagramTone | ((value: number, index: number) => DiagramTone)
  stagger?: number
  duration?: number
}

export function Bars({
  values,
  x = INSET,
  baseline,
  step = 5.2,
  barWidth = 3.2,
  radius = 1,
  minHeight = 1,
  showBaseline = false,
  baselineClassName,
  tone = "primary",
  stagger: staggerStep = 0.01,
  duration = 0.25,
  className,
  ...props
}: DiagramBarsProps) {
  const node = useContext(DiagramNodeContext)
  const nodeWidth = node?.width ?? DEFAULT_BOX.width
  const baselineY = baseline ?? (node?.height ?? DEFAULT_BOX.height) - 30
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
          y1={baselineY}
          x2={Math.max(x, nodeWidth - x + 2)}
          y2={baselineY}
          className={cn("stroke-border", baselineClassName)}
        />
      )}
      <NodeContent stagger={staggerStep}>
        {values.map((value, index) => {
          const positive = value >= 0
          const height = Math.max(minHeight, Math.abs(value))
          const barTone = typeof tone === "function" ? tone(value, index) : tone
          return (
            <m.rect
              key={index}
              data-slot="diagram-bar"
              x={x + index * step}
              y={positive ? baselineY - height : baselineY}
              width={barWidth}
              height={height}
              rx={radius}
              className={toneVariants({ tone: barTone })}
              style={{
                transformBox: "fill-box",
                transformOrigin: positive ? "bottom" : "top",
              }}
              variants={barVariants}
            />
          )
        })}
      </NodeContent>
    </g>
  )
}

export type DiagramTextProps = ComponentProps<"text"> & {
  size?: DiagramTextSize
  tone?: DiagramTone
}

export function Text({
  size = "body",
  tone = "default",
  className,
  ...props
}: DiagramTextProps) {
  return (
    <text
      data-slot="diagram-text"
      className={cn(toneVariants({ tone }), textVariants({ size }), className)}
      {...props}
    />
  )
}

export type DiagramSpanProps = ComponentProps<"tspan"> & { tone: DiagramTone }

export function Span({ tone, className, ...props }: DiagramSpanProps) {
  return (
    <tspan
      data-slot="diagram-span"
      className={cn(toneVariants({ tone }), className)}
      {...props}
    />
  )
}

export interface DiagramRow {
  readonly label: string
  readonly value: ReactNode
}

function LabeledValue({
  label,
  value,
  y,
  tone,
}: DiagramRow & { y: number; tone: DiagramTone }) {
  const width = useContext(DiagramNodeContext)?.width ?? DEFAULT_BOX.width
  return (
    <>
      <Text x={INSET} y={y} size="label" tone="muted">
        {label}
      </Text>
      <Text x={width - INSET} y={y} size="label" tone={tone} textAnchor="end">
        {value}
      </Text>
    </>
  )
}

export type DiagramRowsProps = {
  rows: readonly DiagramRow[]
  tone?: DiagramTone
}

export function Rows({ rows, tone = "default" }: DiagramRowsProps) {
  return (
    <NodeContent stagger={0.03}>
      {rows.map((row, index) => (
        <Reveal key={row.label}>
          <LabeledValue {...row} y={52 + index * 17} tone={tone} />
        </Reveal>
      ))}
    </NodeContent>
  )
}

export interface DiagramMeter extends DiagramRow {
  /** Filled share of the track, from 0 to 1. */
  readonly fraction: number
  readonly tone: DiagramTone
}

export type DiagramMetersProps = { meters: readonly DiagramMeter[] }

export function Meters({ meters }: DiagramMetersProps) {
  const width = useContext(DiagramNodeContext)?.width ?? DEFAULT_BOX.width
  return (
    <NodeContent stagger={0.08}>
      {meters.map(({ label, value, fraction, tone }, index) => {
        const y = 50 + index * 36
        return (
          <g key={label} data-slot="diagram-meter">
            <LabeledValue
              label={label}
              value={value}
              y={y}
              tone={tone === "primary" ? "primary" : "muted"}
            />
            <m.rect
              x={INSET}
              y={y + 8}
              width={(width - 2 * INSET) * fraction}
              height="8"
              rx="2"
              className={toneVariants({ tone })}
              style={{ transformBox: "fill-box", transformOrigin: "left" }}
              variants={{
                hidden: { scaleX: 0 },
                visible: {
                  scaleX: 1,
                  transition: { duration: 0.35, ease: easeOut },
                },
              }}
            />
          </g>
        )
      })}
    </NodeContent>
  )
}

export type DiagramStatProps = {
  value: ReactNode
  caption?: ReactNode
  tone?: DiagramTone
}

export function Stat({ value, caption, tone = "primary" }: DiagramStatProps) {
  return (
    <NodeContent>
      <Reveal>
        <Text x={INSET} y={74} size="value" tone={tone}>
          {value}
        </Text>
        {caption !== undefined && (
          <Text x={INSET} y={98} tone="muted">
            {caption}
          </Text>
        )}
      </Reveal>
    </NodeContent>
  )
}

export type DiagramTextStackProps = ComponentProps<"g"> & {
  x?: number
  y?: number
  lineHeight?: number
}

export function TextStack({
  x = INSET,
  y = 62,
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
