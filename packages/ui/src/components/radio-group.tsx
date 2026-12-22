import { Radio as RadioPrimitive } from "@base-ui/react/radio"
import { RadioGroup as RadioGroupPrimitive } from "@base-ui/react/radio-group"
import { createContext, useContext } from "react"
import {
  RadioGroup as GeneratedRadioGroup,
  RadioGroupItem as GeneratedRadioGroupItem,
} from "../generated/radio-group"
import { disabledState, focusRing } from "../lib/styles"
import { cn } from "../lib/utils"

type RadioGroupVariant = "default" | "pill"

const VariantContext = createContext<RadioGroupVariant>("default")

/** `pill` renders items with text children as a segmented control. */
function RadioGroup({
  variant = "default",
  className,
  ...props
}: RadioGroupPrimitive.Props & { variant?: RadioGroupVariant }) {
  return (
    <VariantContext.Provider value={variant}>
      <GeneratedRadioGroup
        data-variant={variant}
        className={cn(
          variant === "pill" &&
            "inline-flex w-auto flex-wrap items-center gap-1 rounded-full bg-muted p-1",
          className
        )}
        {...props}
      />
    </VariantContext.Provider>
  )
}

function RadioGroupItem({
  className,
  children,
  ...props
}: RadioPrimitive.Root.Props) {
  const variant = useContext(VariantContext)

  if (children === undefined) {
    return <GeneratedRadioGroupItem className={className} {...props} />
  }

  return (
    <RadioPrimitive.Root
      data-slot="radio-group-item"
      className={cn(
        "group/radio-group-item peer relative flex aspect-square size-4 shrink-0 items-center justify-center rounded-full border border-input bg-transparent text-primary transition-colors after:absolute after:-inset-x-3 after:-inset-y-2 aria-invalid:border-destructive aria-invalid:ring-3 aria-invalid:ring-destructive/20 data-checked:border-primary data-checked:bg-primary data-checked:text-primary-foreground dark:bg-input/30 dark:aria-invalid:border-destructive/50 dark:aria-invalid:ring-destructive/40 dark:data-checked:bg-primary",
        variant === "pill" &&
          "aspect-auto size-auto cursor-pointer border-transparent px-2.5 py-0.5 text-xs text-muted-foreground after:hidden hover:text-foreground data-checked:border-transparent data-checked:bg-card data-checked:font-medium data-checked:text-foreground data-checked:shadow-xs dark:bg-transparent dark:data-checked:bg-card",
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
