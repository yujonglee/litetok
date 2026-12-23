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

const NODE_WIDTH = 170
const NODE_HEIGHT = { regular: 140, tall: 176 }
const COLUMN_PITCH = 230
const ROW_PADDING = 20
const INSET = 16
const EDGE_START = 0.08
const EDGE_STEP = 0.22
const CONTENT_OFFSET = 0.12

interface PositionedNode {
  readonly id: string
  readonly index: number
  readonly x: number
  readonly y: number
  readonly height: number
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

type DiagramTone = NonNullable<VariantProps<typeof toneVariants>["tone"]>

const textVariants = cva("", {
  variants: {
    size: {
      label: "text-[12px]",
      body: "text-[14px]",
      value: "text-[26px]",
    },
  },
})

type DiagramTextSize = NonNullable<VariantProps<typeof textVariants>["size"]>

function collectNodeIds(children: ReactNode): string[] {
  const ids: string[] = []
  Children.forEach(children, (child) => {
    if (!isValidElement(child)) return
    if (child.type === Fragment) {
      ids.push(
        ...collectNodeIds((child.props as { children?: ReactNode }).children)
      )
    } else if (child.type === Node) {
      ids.push((child.props as DiagramNodeProps).id)
    }
  })
  return ids
}

function layoutNodes(ids: readonly string[], columns: 2 | 4, height: number) {
  const rowPitch = height + 2 * ROW_PADDING
  const nodes: PositionedNode[] = ids.map((id, index) => ({
    id,
    index,
    x: (index % columns) * COLUMN_PITCH,
    y: ROW_PADDING + Math.floor(index / columns) * rowPitch,
    height,
  }))
  const usedColumns = Math.min(columns, Math.max(1, ids.length))
  const rows = Math.max(1, Math.ceil(ids.length / columns))
  return {
    nodes,
    byId: new Map(nodes.map((node) => [node.id, node])),
    nodeHeight: height,
    width: NODE_WIDTH + (usedColumns - 1) * COLUMN_PITCH,
    height: rows * rowPitch,
  }
}

function flowPath(from: PositionedNode, to: PositionedNode): string {
  if (from.y === to.y) {
    const y = from.y + from.height / 2
    return `M${from.x + NODE_WIDTH + 8} ${y}H${to.x - 8}`
  }

  // Wrap through the space between rows, from the last column back to the first.
  const bottom = from.y + from.height
  const start = from.x + NODE_WIDTH / 2
  const end = to.x + NODE_WIDTH / 2
  return `M${start} ${bottom + 4}V${bottom + ROW_PADDING}H${end}V${to.y - 6}`
}

interface DiagramContextValue {
  readonly layout: ReturnType<typeof layoutNodes>
  readonly markerId: string
}

interface DiagramNodeContextValue {
  readonly height: number
  readonly delay: number
}

const DiagramContext = createContext<DiagramContextValue | null>(null)
const DiagramNodeContext = createContext<DiagramNodeContextValue | null>(null)

function useDiagram(): DiagramContextValue {
  const ctx = useContext(DiagramContext)
  if (!ctx) {
    throw new Error(
      "Diagram subcomponents must be rendered inside <Diagram.Root>."
    )
  }
  return ctx
}

type DiagramRootProps = Omit<SVGMotionProps<SVGSVGElement>, "children"> & {
  size?: keyof typeof NODE_HEIGHT
  label: string
  children?: ReactNode
}

export function Root(props: DiagramRootProps) {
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
  columns,
  size = "regular",
  label,
  className,
  children,
  ...props
}: DiagramRootProps & { columns: 2 | 4 }) {
  const hydrated = useHydrated()
  const markerId = `diagram-arrow-${useId().replace(/:/g, "")}`
  const layout = layoutNodes(
    collectNodeIds(children),
    columns,
    NODE_HEIGHT[size]
  )

  return (
    <MotionProvider>
      <DiagramContext.Provider value={{ layout, markerId }}>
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
              <path d="M0 0L8 4L0 8z" className="fill-muted-foreground" />
            </marker>
          </defs>
          {children}
        </m.svg>
      </DiagramContext.Provider>
    </MotionProvider>
  )
}

const nodeFrameVariants = cva("transition-colors", {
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

type NodeFrameProps = VariantProps<typeof nodeFrameVariants> & {
  height: number
}

function NodeFrame({ height, tone }: NodeFrameProps) {
  return (
    <rect
      data-slot="diagram-node-frame"
      data-tone={tone ?? "default"}
      width={NODE_WIDTH}
      height={height}
      rx={12}
      className={nodeFrameVariants({ tone })}
    />
  )
}

type DiagramNodeProps = Omit<
  ComponentProps<"g">,
  "title" | "x" | "y" | "width" | "height" | "radius"
> & {
  id: string
  title?: ReactNode
  note?: ReactNode
  tone?: NodeFrameProps["tone"]
}

export function Node({
  id,
  title,
  note,
  tone,
  className,
  children,
  ...props
}: DiagramNodeProps) {
  const { layout } = useDiagram()
  const { index, x, y, height } = layout.byId.get(id) ?? {
    index: 0,
    x: 0,
    y: 0,
    height: layout.nodeHeight,
  }
  const value = {
    height,
    delay:
      index === 0 ? 0 : EDGE_START + (index - 1) * EDGE_STEP + CONTENT_OFFSET,
  }

  return (
    <DiagramNodeContext.Provider value={value}>
      <g
        data-slot="diagram-node"
        data-node-id={id}
        transform={`translate(${x} ${y})`}
        className={className}
        {...props}
      >
        <NodeFrame height={height} tone={tone} />
        {title !== undefined && <NodeTitle>{title}</NodeTitle>}
        {children}
        {note !== undefined && <NodeNote height={height}>{note}</NodeNote>}
      </g>
    </DiagramNodeContext.Provider>
  )
}

function NodeTitle({ children }: { children: ReactNode }) {
  return (
    <text
      data-slot="diagram-node-title"
      x={INSET}
      y={28}
      className="fill-foreground text-[16px]"
    >
      {children}
    </text>
  )
}

function NodeContent({
  stagger: step,
  children,
}: {
  stagger?: number
  children: ReactNode
}) {
  const delay = useContext(DiagramNodeContext)?.delay ?? 0
  const delayChildren =
    step === undefined ? delay : stagger(step, { startDelay: delay })
  return (
    <m.g
      data-slot="diagram-node-content"
      variants={{ hidden: {}, visible: { transition: { delayChildren } } }}
    >
      {children}
    </m.g>
  )
}

function NodeNote({
  height,
  children,
}: {
  height: number
  children: ReactNode
}) {
  return (
    <text
      data-slot="diagram-node-note"
      x={INSET}
      y={height - 12}
      className={cn(
        toneVariants({ tone: "muted" }),
        textVariants({ size: "label" })
      )}
    >
      {children}
    </text>
  )
}

function Reveal({ children }: { children: ReactNode }) {
  return (
    <m.g
      data-slot="diagram-reveal"
      variants={{
        hidden: { opacity: 0, y: 4 },
        visible: {
          opacity: 1,
          y: 0,
          transition: { duration: 0.28, ease: easeOut },
        },
      }}
    >
      {children}
    </m.g>
  )
}

type DiagramBarsProps = {
  values: readonly number[]
  baseline?: number
  showBaseline?: boolean
  tone?: DiagramTone | ((value: number, index: number) => DiagramTone)
}

export function Bars({
  values,
  baseline,
  showBaseline = false,
  tone = "primary",
}: DiagramBarsProps) {
  const node = useContext(DiagramNodeContext)
  const baselineY = baseline ?? (node?.height ?? NODE_HEIGHT.regular) - 30
  const barVariants = {
    hidden: { scaleY: 0 },
    visible: {
      scaleY: 1,
      transition: { duration: 0.25, ease: easeOut },
    },
  }

  return (
    <g data-slot="diagram-bars">
      {showBaseline && (
        <line
          data-slot="diagram-bars-baseline"
          x1={INSET - 2}
          y1={baselineY}
          x2={NODE_WIDTH - INSET + 2}
          y2={baselineY}
          className="stroke-border"
        />
      )}
      <NodeContent stagger={0.01}>
        {values.map((value, index) => {
          const positive = value >= 0
          const height = Math.max(1, Math.abs(value))
          const barTone = typeof tone === "function" ? tone(value, index) : tone
          return (
            <m.rect
              key={index}
              data-slot="diagram-bar"
              x={INSET + index * 5.2}
              y={positive ? baselineY - height : baselineY}
              width={3.2}
              height={height}
              rx={1}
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

type DiagramTextProps = ComponentProps<"text"> & {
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

interface DiagramRow {
  readonly label: string
  readonly value: ReactNode
}

function LabeledValue({
  label,
  value,
  y,
  tone,
}: DiagramRow & { y: number; tone: DiagramTone }) {
  return (
    <>
      <Text x={INSET} y={y} size="label" tone="muted">
        {label}
      </Text>
      <Text
        x={NODE_WIDTH - INSET}
        y={y}
        size="label"
        tone={tone}
        textAnchor="end"
      >
        {value}
      </Text>
    </>
  )
}

type DiagramRowsProps = {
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

interface DiagramMeter extends DiagramRow {
  /** Filled share of the track, from 0 to 1. */
  readonly fraction: number
  readonly tone: DiagramTone
}

type DiagramMetersProps = { meters: readonly DiagramMeter[] }

export function Meters({ meters }: DiagramMetersProps) {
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
              width={(NODE_WIDTH - 2 * INSET) * fraction}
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

type DiagramStatProps = {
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

type DiagramTextStackProps = ComponentProps<"g"> & {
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

export function Flow() {
  const { layout, markerId } = useDiagram()
  return (
    <g data-slot="diagram-flow">
      {layout.nodes.slice(1).map((to, index) => {
        const from = layout.nodes[index]
        if (!from) return null
        return (
          <m.path
            key={to.id}
            data-slot="diagram-edge"
            data-from={from.id}
            data-to={to.id}
            data-tone="default"
            data-line="solid"
            d={flowPath(from, to)}
            className="fill-none stroke-muted-foreground"
            strokeWidth="1.5"
            markerEnd={`url(#${markerId})`}
            variants={{
              hidden: { pathLength: 0, opacity: 0 },
              visible: {
                pathLength: 1,
                opacity: 1,
                transition: {
                  duration: 0.28,
                  delay: EDGE_START + index * EDGE_STEP,
                  ease: easeOut,
                },
              },
            }}
          />
        )
      })}
    </g>
  )
}
