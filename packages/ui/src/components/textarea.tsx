import type { ComponentProps } from "react"
import { Textarea as GeneratedTextarea } from "../generated/textarea"
import { cn } from "../lib/utils"

export function Textarea({
  className,
  ...props
}: ComponentProps<typeof GeneratedTextarea>) {
  return (
    <GeneratedTextarea
      // Forced-colors mode drops the shadow ring, so show an outline there.
      className={cn("focus-visible:outline-hidden", className)}
      {...props}
    />
  )
}
