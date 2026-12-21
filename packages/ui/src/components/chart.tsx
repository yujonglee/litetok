import type { ComponentProps } from "react"
import {
  ChartContainer as GeneratedChartContainer,
  ChartLegend,
  ChartLegendContent,
  ChartStyle,
  ChartTooltip,
  ChartTooltipContent,
  type ChartConfig,
} from "../generated/chart"
import { cn } from "../lib/utils"

function ChartContainer({
  className,
  ...props
}: ComponentProps<typeof GeneratedChartContainer>) {
  return (
    <GeneratedChartContainer
      className={cn(
        "[&_.recharts-cartesian-axis-tick-label_text]:fill-muted-foreground",
        className
      )}
      {...props}
    />
  )
}

export {
  ChartContainer,
  ChartLegend,
  ChartLegendContent,
  ChartStyle,
  ChartTooltip,
  ChartTooltipContent,
  type ChartConfig,
}
