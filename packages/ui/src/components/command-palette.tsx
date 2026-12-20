import { cn } from "cn"
import { Search } from "lucide-react"
import { Dialog, DialogContent, DialogDescription, DialogTitle } from "./dialog"
import { Kbd } from "./kbd"
import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useId,
  useMemo,
  useRef,
  useState,
  type ComponentProps,
  type KeyboardEvent,
  type ReactNode,
} from "react"

type CommandEntry = {
  id: string
  label: string
  keywords: string
  onSelect: () => void
}

type CommandPaletteContextValue = {
  open: boolean
  setOpen: (open: boolean) => void
  query: string
  setQuery: (query: string) => void
  activeId: string | null
  setActiveId: (id: string | null) => void
  listId: string
  registerItem: (entry: CommandEntry) => () => void
  visibleIds: readonly string[]
  selectActive: () => void
  moveActive: (delta: number) => void
}

const CommandPaletteContext = createContext<CommandPaletteContextValue | null>(
  null
)

function useCommandPalette() {
  const ctx = useContext(CommandPaletteContext)
  if (!ctx)
    throw new Error(
      "CommandPalette subcomponents must be rendered inside CommandPalette.Root"
    )
  return ctx
}

function matchesQuery(query: string, label: string, keywords: string) {
  const trimmed = query.trim().toLowerCase()
  if (!trimmed) return true
  const haystack = `${label} ${keywords}`.toLowerCase()
  return trimmed.split(/\s+/).every((part) => haystack.includes(part))
}

export type CommandPaletteRootProps = {
  open?: boolean
  defaultOpen?: boolean
  onOpenChange?: (open: boolean) => void
  /** Bind Cmd/Ctrl+K globally to toggle the palette. Defaults to true. */
  shortcut?: boolean
  children: ReactNode
}

export function Root({
  open: controlledOpen,
  defaultOpen = false,
  onOpenChange,
  shortcut = true,
  children,
}: CommandPaletteRootProps) {
  const [uncontrolledOpen, setUncontrolledOpen] = useState(defaultOpen)
  const open = controlledOpen ?? uncontrolledOpen
  const [query, setQuery] = useState("")
  const [activeId, setActiveId] = useState<string | null>(null)
  const [entries, setEntries] = useState<readonly CommandEntry[]>([])
  const listId = useId()

  const setOpen = useCallback(
    (next: boolean) => {
      if (controlledOpen === undefined) setUncontrolledOpen(next)
      onOpenChange?.(next)
      if (!next) {
        setQuery("")
        setActiveId(null)
      }
    },
    [controlledOpen, onOpenChange]
  )

  useEffect(() => {
    if (!shortcut) return
    const onKeyDown = (event: globalThis.KeyboardEvent) => {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k") {
        event.preventDefault()
        setOpen(!open)
      }
    }
    window.addEventListener("keydown", onKeyDown)
    return () => window.removeEventListener("keydown", onKeyDown)
  }, [shortcut, open, setOpen])

  const registerItem = useCallback((entry: CommandEntry) => {
    setEntries((prev) => [
      ...prev.filter((item) => item.id !== entry.id),
      entry,
    ])
    return () => {
      setEntries((prev) => prev.filter((item) => item.id !== entry.id))
    }
  }, [])

  const visibleEntries = useMemo(
    () =>
      entries.filter((entry) =>
        matchesQuery(query, entry.label, entry.keywords)
      ),
    [entries, query]
  )

  const visibleIds = useMemo(
    () => visibleEntries.map((entry) => entry.id),
    [visibleEntries]
  )

  const resolvedActiveId = useMemo(() => {
    if (activeId && visibleIds.includes(activeId)) return activeId
    return visibleIds[0] ?? null
  }, [activeId, visibleIds])

  const moveActive = useCallback(
    (delta: number) => {
      if (visibleIds.length === 0) return
      const currentIndex = resolvedActiveId
        ? visibleIds.indexOf(resolvedActiveId)
        : 0
      const nextIndex =
        (currentIndex + delta + visibleIds.length) % visibleIds.length
      setActiveId(visibleIds[nextIndex] ?? null)
    },
    [visibleIds, resolvedActiveId]
  )

  const selectActive = useCallback(() => {
    const target = visibleEntries.find((entry) => entry.id === resolvedActiveId)
    if (!target) return
    target.onSelect()
    setOpen(false)
  }, [visibleEntries, resolvedActiveId, setOpen])

  const value = useMemo(
    () => ({
      open,
      setOpen,
      query,
      setQuery,
      activeId: resolvedActiveId,
      setActiveId,
      listId,
      registerItem,
      visibleIds,
      selectActive,
      moveActive,
    }),
    [
      open,
      setOpen,
      query,
      resolvedActiveId,
      listId,
      registerItem,
      visibleIds,
      selectActive,
      moveActive,
    ]
  )

  return (
    <CommandPaletteContext.Provider value={value}>
      <Dialog open={open} onOpenChange={setOpen}>
        {children}
      </Dialog>
    </CommandPaletteContext.Provider>
  )
}

export function Content({
  title = "Command palette",
  description = "Search and run commands",
  className,
  children,
}: {
  title?: string
  description?: string
  className?: string
  children: ReactNode
}) {
  return (
    <DialogContent
      showCloseButton={false}
      className={cn(
        "top-[18%] translate-y-0 gap-0 overflow-hidden p-0 sm:max-w-lg",
        className
      )}
    >
      <DialogTitle className="sr-only">{title}</DialogTitle>
      <DialogDescription className="sr-only">{description}</DialogDescription>
      {children}
    </DialogContent>
  )
}

export function Input({
  className,
  placeholder = "Type a command or search...",
  ...props
}: ComponentProps<"input">) {
  const { query, setQuery, listId, activeId, moveActive, selectActive } =
    useCommandPalette()
  const inputRef = useRef<HTMLInputElement>(null)

  useEffect(() => {
    inputRef.current?.focus()
  }, [])

  const handleKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === "ArrowDown") {
      event.preventDefault()
      moveActive(1)
    } else if (event.key === "ArrowUp") {
      event.preventDefault()
      moveActive(-1)
    } else if (event.key === "Enter") {
      event.preventDefault()
      selectActive()
    }
    props.onKeyDown?.(event)
  }

  return (
    <div
      data-slot="command-palette-input-wrap"
      className="flex items-center gap-2 border-b border-border px-3.5 py-2.5"
    >
      <Search
        aria-hidden="true"
        className="size-4 shrink-0 text-muted-foreground"
      />
      <input
        ref={inputRef}
        type="text"
        role="combobox"
        aria-expanded="true"
        aria-controls={listId}
        aria-activedescendant={activeId ?? undefined}
        aria-label={placeholder}
        placeholder={placeholder}
        value={query}
        onChange={(event) => setQuery(event.target.value)}
        onKeyDown={handleKeyDown}
        data-slot="command-palette-input"
        className={cn(
          "w-full bg-transparent text-sm text-foreground outline-none placeholder:text-muted-foreground",
          className
        )}
        {...props}
      />
      <Kbd className="shrink-0">Esc</Kbd>
    </div>
  )
}

export function List({ className, children, ...props }: ComponentProps<"div">) {
  const { listId } = useCommandPalette()
  return (
    <div
      id={listId}
      role="listbox"
      aria-label="Commands"
      data-slot="command-palette-list"
      className={cn("max-h-80 overflow-y-auto p-1.5", className)}
      {...props}
    >
      {children}
    </div>
  )
}

export function Group({
  heading,
  className,
  children,
  ...props
}: ComponentProps<"div"> & { heading: string }) {
  const headingId = useId()
  return (
    <div
      role="group"
      aria-labelledby={headingId}
      data-slot="command-palette-group"
      className={cn(
        "py-1 [&:not(:has([data-slot=command-palette-item]))]:hidden",
        className
      )}
      {...props}
    >
      <div
        id={headingId}
        data-slot="command-palette-group-heading"
        className="px-2.5 py-1 text-xs font-medium text-muted-foreground"
      >
        {heading}
      </div>
      {children}
    </div>
  )
}

export type CommandPaletteItemProps = Omit<
  ComponentProps<"button">,
  "onSelect"
> & {
  label: string
  keywords?: string
  onSelect: () => void
}

export function Item({
  label,
  keywords = "",
  onSelect,
  className,
  children,
  ...props
}: CommandPaletteItemProps) {
  const { query, activeId, setActiveId, registerItem, setOpen } =
    useCommandPalette()
  const id = useId()
  const itemRef = useRef<HTMLButtonElement>(null)
  const onSelectRef = useRef(onSelect)
  onSelectRef.current = onSelect

  useEffect(() => {
    return registerItem({
      id,
      label,
      keywords,
      onSelect: () => onSelectRef.current(),
    })
  }, [id, label, keywords, registerItem])

  const isVisible = matchesQuery(query, label, keywords)
  const isActive = isVisible && activeId === id

  useEffect(() => {
    if (isActive) itemRef.current?.scrollIntoView({ block: "nearest" })
  }, [isActive])

  if (!isVisible) return null

  return (
    <button
      ref={itemRef}
      id={id}
      type="button"
      role="option"
      tabIndex={-1}
      aria-selected={isActive}
      data-slot="command-palette-item"
      data-state={isActive ? "active" : "inactive"}
      onMouseEnter={() => setActiveId(id)}
      onClick={() => {
        onSelectRef.current()
        setOpen(false)
      }}
      className={cn(
        "flex w-full cursor-pointer items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-sm text-foreground transition-colors outline-none",
        "data-[state=active]:bg-muted data-[state=active]:text-foreground dark:data-[state=active]:bg-foreground/15",
        "[&_svg]:size-4 [&_svg]:shrink-0 [&_svg]:text-muted-foreground",
        className
      )}
      {...props}
    >
      {children ?? <span>{label}</span>}
    </button>
  )
}

export function Empty({
  className,
  children = "No matching commands.",
  ...props
}: ComponentProps<"div">) {
  const { visibleIds } = useCommandPalette()
  if (visibleIds.length > 0) return null
  return (
    <div
      data-slot="command-palette-empty"
      className={cn(
        "px-3 py-8 text-center text-sm text-muted-foreground",
        className
      )}
      {...props}
    >
      {children}
    </div>
  )
}

export function Shortcut({ className, ...props }: ComponentProps<typeof Kbd>) {
  return (
    <Kbd
      data-slot="command-palette-shortcut"
      className={cn("ml-auto", className)}
      {...props}
    />
  )
}
