export const focusRing =
  "outline-hidden focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50"

export const pillNav =
  "no-scrollbar flex gap-1 scroll-px-1 overflow-x-auto bg-muted p-1 font-medium whitespace-nowrap"

export const pillNavLink = `relative inline-flex shrink-0 items-center justify-center rounded-full px-3 py-1.5 ${focusRing} focus-visible:ring-inset`

export const disabledState =
  "disabled:pointer-events-none disabled:opacity-50 aria-disabled:pointer-events-none aria-disabled:opacity-50 data-disabled:pointer-events-none data-disabled:opacity-50"

export const iconSvg =
  "[&_svg]:pointer-events-none [&_svg]:shrink-0 [&_svg:not([class*='size-'])]:size-4"

export const codeText = "font-mono text-xs leading-5 sm:text-sm sm:leading-6"
