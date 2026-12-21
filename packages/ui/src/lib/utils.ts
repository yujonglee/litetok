import type { Ref, RefCallback } from "react"

export { cva, cx, type VariantProps } from "class-variance-authority"
export { cn } from "cn"

export function mergeRefs<T>(
  ...refs: Array<Ref<T> | undefined>
): RefCallback<T> {
  return (node) => {
    for (const ref of refs) {
      if (typeof ref === "function") ref(node)
      else if (ref && "current" in ref) ref.current = node
    }
  }
}
