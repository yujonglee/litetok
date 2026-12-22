import { Radio as RadioPrimitive } from "@base-ui/react/radio"
import {
  RadioGroup,
  RadioGroupItem as GeneratedRadioGroupItem,
} from "../generated/radio-group"
import { disabledState, focusRing } from "../lib/styles"
import { cn } from "../lib/utils"

function RadioGroupItem({
  className,
  children,
  ...props
}: RadioPrimitive.Root.Props) {
  if (children === undefined) {
    return <GeneratedRadioGroupItem className={className} {...props} />
  }

  return (
    <RadioPrimitive.Root
      data-slot="radio-group-item"
      className={cn(
        "group/radio-group-item peer relative flex aspect-square size-4 shrink-0 items-center justify-center rounded-full border border-input bg-transparent text-primary transition-colors after:absolute after:-inset-x-3 after:-inset-y-2 aria-invalid:border-destructive aria-invalid:ring-3 aria-invalid:ring-destructive/20 data-checked:border-primary data-checked:bg-primary data-checked:text-primary-foreground dark:bg-input/30 dark:aria-invalid:border-destructive/50 dark:aria-invalid:ring-destructive/40 dark:data-checked:bg-primary",
        focusRing,
        disabledState,
        className
      )}
      {...props}
    >
      {children}
    </RadioPrimitive.Root>
  )
}

export { RadioGroup, RadioGroupItem }
