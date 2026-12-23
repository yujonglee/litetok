import * as m from "motion/react-m"
import type { ComponentProps } from "react"
import { snappySpring } from "../lib/motion"
import { cn } from "../lib/utils"

/** Marks the active item in a `bg-muted` pill list. It slides between items that share a `layoutId`. */
export function PillIndicator({
  className,
  transition,
  ...props
}: ComponentProps<typeof m.span>) {
  return (
    <m.span
      aria-hidden="true"
      transition={transition ?? snappySpring}
      className={cn(
        "pointer-events-none absolute inset-0 rounded-full bg-background shadow-xs",
        className
      )}
      {...props}
    />
  )
}
