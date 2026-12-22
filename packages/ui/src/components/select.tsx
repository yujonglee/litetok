import {
  Input as InputPrimitive,
  SearchField,
  type SearchFieldProps,
} from "react-aria-components"
import { SearchIcon } from "lucide-react"
import { InputGroup, InputGroupAddon } from "../generated/input-group"
import { cn } from "../lib/utils"

export * from "../generated/select"
export { Autocomplete, useFilter } from "react-aria-components"

// The generated SelectInput renders a Base UI input, which ignores React Aria's search context.
export function SelectInput({
  className,
  placeholder,
  ...props
}: Omit<SearchFieldProps, "children" | "className"> & {
  className?: string
  placeholder?: string
}) {
  return (
    <SearchField
      autoFocus
      data-slot="select-input-wrapper"
      className={cn("p-1 pb-0", className)}
      {...props}
    >
      <InputGroup>
        <InputPrimitive
          data-slot="input-group-control"
          placeholder={placeholder}
          className="h-full w-full min-w-0 flex-1 bg-transparent px-2 text-base outline-none placeholder:text-muted-foreground md:text-sm [&::-webkit-search-cancel-button]:hidden"
        />
        <InputGroupAddon>
          <SearchIcon className="size-4 shrink-0 opacity-50" />
        </InputGroupAddon>
      </InputGroup>
    </SearchField>
  )
}
