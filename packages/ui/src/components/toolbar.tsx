import { Toolbar as ToolbarPrimitive } from "@base-ui/react/toolbar"

/** One tab stop. The left and right arrow keys move between its buttons. */
function Toolbar(props: ToolbarPrimitive.Root.Props) {
  return <ToolbarPrimitive.Root data-slot="toolbar" {...props} />
}

/** Every button in a Toolbar must be a ToolbarButton. Pass it to `render` on tooltip and menu triggers. */
function ToolbarButton(props: ToolbarPrimitive.Button.Props) {
  return <ToolbarPrimitive.Button data-slot="toolbar-button" {...props} />
}

export { Toolbar, ToolbarButton }
