import { domLayout, LazyMotion, MotionConfig } from "motion/react"
import { useSyncExternalStore, type ComponentProps } from "react"

const subscribe = () => () => {}

export function scrollBehavior(): ScrollBehavior {
  return window.matchMedia("(prefers-reduced-motion: reduce)").matches
    ? "instant"
    : "smooth"
}

export function useHydrated(): boolean {
  return useSyncExternalStore(
    subscribe,
    () => true,
    () => false
  )
}

export const easeOut = [0.22, 1, 0.36, 1] as const

export const snappySpring = {
  type: "spring",
  visualDuration: 0.25,
  bounce: 0.15,
} as const
export const quickFade = { duration: 0.18, ease: easeOut } as const

export type MotionProviderProps = ComponentProps<typeof MotionConfig>

export function MotionProvider({
  reducedMotion = "user",
  children,
  ...props
}: MotionProviderProps) {
  return (
    <LazyMotion features={domLayout} strict>
      <MotionConfig reducedMotion={reducedMotion} {...props}>
        {children}
      </MotionConfig>
    </LazyMotion>
  )
}
