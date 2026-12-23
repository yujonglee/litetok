import * as m from "motion/react-m"
import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useId,
  useRef,
  useState,
  type ComponentProps,
  type MouseEvent,
  type ReactNode,
} from "react"
import { MotionProvider, scrollBehavior, snappySpring } from "../lib/motion"
import { pillNav, pillNavLink } from "../lib/styles"
import { cn, mergeRefs } from "../lib/utils"

type ScrollNavContextValue = {
  active: string | undefined
  indicatorId: string
  onValueChange: (value: string) => void
}

const ScrollNavContext = createContext<ScrollNavContextValue | null>(null)

function useScrollNavContext() {
  const ctx = useContext(ScrollNavContext)
  if (!ctx) {
    throw new Error(
      "ScrollNav components must be rendered within ScrollNav.Root"
    )
  }
  return ctx
}

export type RootProps = Omit<ComponentProps<typeof m.nav>, "children"> & {
  value?: string
  defaultValue?: string
  onValueChange?: (value: string) => void
  children?: ReactNode
}

export type LinkProps = ComponentProps<"a"> & {
  value: string
  indicator?: ReactNode
}

export type IndicatorProps = ComponentProps<typeof m.span>

// Keep defaultValue support for callers without a scroll spy.
export function Root({
  value,
  defaultValue,
  onValueChange,
  ...props
}: RootProps) {
  const [uncontrolled, setUncontrolled] = useState(defaultValue)
  return (
    <ControlledRoot
      {...props}
      value={value ?? uncontrolled}
      onValueChange={(next) => {
        if (value === undefined) setUncontrolled(next)
        onValueChange?.(next)
      }}
    />
  )
}

type ControlledRootProps = Omit<
  RootProps,
  "defaultValue" | "value" | "onValueChange"
> & {
  value: string | undefined
  onValueChange: (value: string) => void
}

export function ControlledRoot({
  className,
  value: active,
  onValueChange,
  children,
  ...props
}: ControlledRootProps) {
  const indicatorId = useId()
  return (
    <MotionProvider>
      <ScrollNavContext.Provider value={{ active, indicatorId, onValueChange }}>
        <m.nav
          data-slot="scroll-nav"
          layoutScroll
          className={cn(pillNav, "rounded-full text-sm", className)}
          {...props}
        >
          {children}
        </m.nav>
      </ScrollNavContext.Provider>
    </MotionProvider>
  )
}

export function Indicator({ className, transition, ...props }: IndicatorProps) {
  const { indicatorId } = useScrollNavContext()
  return (
    <m.span
      data-slot="scroll-nav-indicator"
      layoutId={indicatorId}
      transition={transition ?? snappySpring}
      aria-hidden="true"
      className={cn(
        "pointer-events-none absolute inset-0 rounded-full bg-primary/15",
        className
      )}
      {...props}
    />
  )
}

function revealActiveLink(link: HTMLAnchorElement | null) {
  const nav = link?.closest("nav")
  if (link && nav && nav.scrollWidth > nav.clientWidth) {
    link.scrollIntoView({ block: "nearest", inline: "nearest" })
  }
}

type ClickInit = Pick<
  globalThis.MouseEvent,
  "defaultPrevented" | "button" | "metaKey" | "ctrlKey" | "shiftKey" | "altKey"
>

export function isPlainClick(event: ClickInit) {
  return (
    !event.defaultPrevented &&
    event.button === 0 &&
    !event.metaKey &&
    !event.ctrlKey &&
    !event.shiftKey &&
    !event.altKey
  )
}

export function followHash(
  event: ClickInit & { preventDefault(): void },
  hash: string
) {
  if (!isPlainClick(event)) return false
  event.preventDefault()
  if (window.location.hash !== hash) window.history.pushState(null, "", hash)
  return true
}

export function Link({
  className,
  children,
  value,
  href,
  indicator,
  onClick,
  ref,
  ...props
}: LinkProps) {
  const { active, onValueChange } = useScrollNavContext()
  const isActive = active === value
  const resolvedHref = href ?? `#${encodeURIComponent(value)}`
  const linkRef = useRef<HTMLAnchorElement>(null)
  const setLinkRef = useCallback(
    (node: HTMLAnchorElement | null) => {
      mergeRefs(linkRef, ref)(node)
    },
    [ref]
  )

  useEffect(() => {
    if (isActive) revealActiveLink(linkRef.current)
  }, [isActive])

  const handleClick = (event: MouseEvent<HTMLAnchorElement>) => {
    onClick?.(event)
    if (followHash(event, resolvedHref)) onValueChange(value)
  }

  return (
    <a
      data-slot="scroll-nav-link"
      data-state={isActive ? "active" : "inactive"}
      href={resolvedHref}
      aria-current={isActive ? "location" : undefined}
      ref={setLinkRef}
      onClick={handleClick}
      className={cn(
        pillNavLink,
        "transition-colors data-[state=inactive]:hover:bg-foreground/10 data-[state=active]:text-primary",
        className
      )}
      {...props}
    >
      {isActive && (indicator !== undefined ? indicator : <Indicator />)}
      <span className="relative z-10">{children}</span>
    </a>
  )
}

export type ScrollSpyOptions = {
  ids: readonly string[]
  getContainer: () => HTMLElement | null
  getContent?: (container: HTMLElement) => Element | null
  offset?: number
}

/**
 * Tracks the active section inside a scroll container and returns props
 * (`value`, `onValueChange`) that spread directly onto `ScrollNav.Root`.
 */
export function useScrollSpy({
  ids,
  getContainer,
  getContent,
  offset = 48,
}: ScrollSpyOptions) {
  const [value, setValue] = useState<string>()
  const containerRef = useRef<HTMLElement | null>(null)
  const lockedRef = useRef<{ target: HTMLElement; height: number } | null>(null)
  const unlockTimerRef = useRef<number | undefined>(undefined)

  const idsKey = ids.join("\0")
  const idsRef = useRef(ids)
  idsRef.current = ids

  const getContainerRef = useRef(getContainer)
  getContainerRef.current = getContainer
  const getContentRef = useRef(getContent)
  getContentRef.current = getContent

  const clearLock = useCallback(() => {
    lockedRef.current = null
    if (unlockTimerRef.current !== undefined) {
      window.clearTimeout(unlockTimerRef.current)
      unlockTimerRef.current = undefined
    }
  }, [])

  const scrollTo = useCallback(
    (id: string, activeId = id) => {
      const container = containerRef.current ?? getContainerRef.current()
      const target = document.getElementById(id)
      setValue(activeId)
      if (!container || !target) return

      clearLock()
      lockedRef.current = { target, height: container.scrollHeight }
      unlockTimerRef.current = window.setTimeout(clearLock, 800)
      target.scrollIntoView({ behavior: scrollBehavior(), block: "start" })
    },
    [clearLock]
  )

  useEffect(() => {
    const container = getContainerRef.current()
    containerRef.current = container
    if (!container) return

    const currentIds = idsRef.current
    const targets = currentIds.map((id) => document.getElementById(id))

    const resolveActive = () => {
      const atBottom =
        container.scrollHeight > container.clientHeight &&
        container.scrollTop + container.clientHeight >=
          container.scrollHeight - 2
      if (atBottom) {
        for (let i = targets.length - 1; i >= 0; i--) {
          const el = targets[i]
          if (el) return el.id
        }
      }
      const top = container.getBoundingClientRect().top + offset
      for (let i = targets.length - 1; i >= 0; i--) {
        const el = targets[i]
        if (el && el.getBoundingClientRect().top <= top) return el.id
      }
      return currentIds[0]
    }

    // Lazy content can resize even on the frame after native scrollend.
    // Once scrolling settles, realign only if the layout changed during the jump.
    const settle = () => {
      const lock = lockedRef.current
      clearLock()
      if (lock && container.scrollHeight !== lock.height) {
        lock.target.scrollIntoView({ behavior: "instant", block: "start" })
      }
    }

    const onScroll = () => {
      if (lockedRef.current !== null) {
        if (unlockTimerRef.current !== undefined) {
          window.clearTimeout(unlockTimerRef.current)
        }
        unlockTimerRef.current = window.setTimeout(settle, 150)
        return
      }
      setValue(resolveActive())
    }

    const onUserInterrupt = () => {
      if (lockedRef.current !== null) {
        clearLock()
      }
    }

    const syncFromHash = (onlyIfAtTop: boolean) => {
      if ((onlyIfAtTop && container.scrollTop) || !location.hash) return
      const target = targets.find(
        (el) => el && `#${encodeURIComponent(el.id)}` === location.hash
      )
      const matched = target ?? container.querySelector<HTMLElement>(":target")
      if (!matched) return
      clearLock()
      matched.scrollIntoView({ behavior: "auto", block: "start" })
      setValue(target ? target.id : resolveActive())
    }

    const onPageShow = () => syncFromHash(true)
    const onHashChange = (event: HashChangeEvent) => {
      if (location.hash) {
        syncFromHash(false)
        return
      }
      // The router restores window scroll, but our sections scroll inside
      // their own container. Handle Back from a section to the page root.
      const previous = new URL(event.oldURL).hash.slice(1)
      if (
        container.contains(
          document.getElementById(decodeURIComponent(previous))
        )
      ) {
        clearLock()
        container.scrollTo({ top: 0, behavior: "instant" })
        setValue(currentIds[0])
      }
    }

    const controller = new AbortController()
    const { signal } = controller
    if (document.readyState === "complete") onPageShow()
    else window.addEventListener("pageshow", onPageShow, { once: true, signal })

    container.addEventListener("scroll", onScroll, { passive: true, signal })
    window.addEventListener("keydown", onUserInterrupt, { signal })
    for (const type of ["wheel", "touchstart", "pointerdown"]) {
      container.addEventListener(type, onUserInterrupt, {
        passive: true,
        signal,
      })
    }
    window.addEventListener("hashchange", onHashChange, { signal })

    const observer = new ResizeObserver(() => {
      if (lockedRef.current === null) setValue(resolveActive())
    })
    const content = getContentRef.current?.(container)
    if (content) observer.observe(content)

    setValue(resolveActive())

    return () => {
      clearLock()
      controller.abort()
      observer.disconnect()
    }
  }, [idsKey, offset, clearLock])

  return { value, onValueChange: scrollTo }
}
