import type { ComponentProps } from "react"
import { DialogContent as GeneratedDialogContent } from "../generated/dialog"
import { cn } from "../lib/utils"

export {
  Dialog,
  DialogClose,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogOverlay,
  DialogPortal,
  DialogTitle,
  DialogTrigger,
} from "../generated/dialog"

export function DialogContent({
  className,
  ...props
}: ComponentProps<typeof GeneratedDialogContent>) {
  return (
    <GeneratedDialogContent
      className={cn(
        "max-h-[calc(100dvh-2rem)] overflow-y-auto rounded-2xl border border-border shadow-xl ring-0",
        className
      )}
      {...props}
    />
  )
}
