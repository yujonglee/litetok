import { cn } from "cn"
import * as m from "motion/react-m"
import {
  createContext,
  useContext,
  useId,
  useState,
  type ComponentProps,
} from "react"
import { useLocalStorage } from "usehooks-ts"
import { MotionProvider, snappySpring } from "../lib/motion"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "./tabs"

const raw = (value: string) => value

type TabsMotionContext = {
  active: unknown
  indicatorId: string
}

const Context = createContext<TabsMotionContext | null>(null)

/** Spread onto Root to remember a selection. The first value is the SSR and stale-key fallback. */
export function useStoredTab(storageKey: string, values: readonly string[]) {
  const [saved, save] = useLocalStorage(storageKey, values[0] ?? "", {
    initializeWithValue: false,
    serializer: raw,
    deserializer: raw,
  })
  return {
    value: values.includes(saved) ? saved : (values[0] ?? null),
    onValueChange(next: string | null) {
      if (next !== null) save(next)
    },
  }
}

export type RootProps = ComponentProps<typeof Tabs>
export type ListProps = ComponentProps<typeof TabsList>
export type TriggerProps = ComponentProps<typeof TabsTrigger>
export type ContentProps = ComponentProps<typeof TabsContent>

export function Root({
  className,
  value,
  defaultValue,
  onValueChange,
  ...props
}: RootProps) {
  const indicatorId = useId()
  const [uncontrolled, setUncontrolled] = useState(defaultValue)
  const active = value !== undefined ? value : uncontrolled

  return (
    <MotionProvider>
      <Context.Provider value={{ active, indicatorId }}>
        <Tabs
          data-slot="code-tabs"
          className={cn("gap-3", className)}
          value={value}
          defaultValue={defaultValue}
          onValueChange={(next, eventDetails) => {
            if (value === undefined) setUncontrolled(next)
            onValueChange?.(next, eventDetails)
          }}
          {...props}
        />
      </Context.Provider>
    </MotionProvider>
  )
}

/** Give the keyboard-navigable list an accessible name via aria-label or aria-labelledby. */
export function List({ className, ...props }: ListProps) {
  return (
    <TabsList
      data-slot="code-tabs-list"
      className={cn("rounded-full bg-toolbar", className)}
      {...props}
    />
  )
}

export function Trigger({
  className,
  children,
  value,
  ...props
}: TriggerProps) {
  const motion = useContext(Context)
  const isActive = motion !== null && motion.active === value

  return (
    <TabsTrigger
      data-slot="code-tabs-trigger"
      value={value}
      className={cn(
        "cursor-pointer rounded-full px-3 text-xs text-muted-foreground",
        "data-active:bg-transparent data-active:text-primary dark:data-active:border-transparent dark:data-active:bg-transparent dark:data-active:text-primary group-data-[variant=default]/tabs-list:data-active:shadow-none",
        className
      )}
      {...props}
    >
      {isActive && (
        <m.span
          layoutId={motion.indicatorId}
          aria-hidden="true"
          transition={snappySpring}
          className="pointer-events-none absolute inset-0 rounded-full bg-primary/15"
        />
      )}
      <span className="relative z-10">{children}</span>
    </TabsTrigger>
  )
}

/** Keep editors mounted across tab changes so readers retain their edits. */
export function Content({ className, ...props }: ContentProps) {
  return (
    <TabsContent
      data-slot="code-tabs-content"
      keepMounted
      className={cn(
        "overflow-hidden rounded-lg border border-border transition-colors focus-within:border-primary hover:not-focus-within:border-border-strong",
        className
      )}
      {...props}
    />
  )
}
