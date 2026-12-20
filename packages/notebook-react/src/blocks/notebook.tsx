import { cn } from '@litetok/ui/lib/utils';
import { X } from 'lucide-react';
import type { ComponentProps } from 'react';

const icons = "[&_svg]:shrink-0 [&_svg:not([class*='size-'])]:size-4";

export function Root({ className, ...props }: ComponentProps<'div'>) {
  return (
    <div
      data-slot="notebook"
      className={cn('group/notebook flex h-dvh flex-col overflow-hidden bg-background text-foreground', className)}
      {...props}
    />
  );
}

export function Header({ className, ...props }: ComponentProps<'header'>) {
  return (
    <header
      data-slot="notebook-header"
      className={cn(
        'grid grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-x-2 gap-y-1.5 px-3 py-1.5 sm:gap-x-3 sm:gap-y-2 sm:px-5 sm:pt-3 sm:pb-2',
        className,
      )}
      {...props}
    />
  );
}

export function Heading({ className, ...props }: ComponentProps<'div'>) {
  return <div data-slot="notebook-heading" className={cn('contents', className)} {...props} />;
}

export function Title({ className, ...props }: ComponentProps<'div'>) {
  return (
    <div
      data-slot="notebook-title"
      className={cn(
        'flex min-w-0 items-center gap-2 text-base font-semibold tracking-tight sm:gap-3 sm:text-lg [&>span]:truncate',
        icons,
        className,
      )}
      {...props}
    />
  );
}

export function Menu({ className, ...props }: ComponentProps<'nav'>) {
  return (
    <nav
      data-slot="notebook-menu"
      className={cn(
        'col-span-full row-start-2 flex gap-1 overflow-x-auto text-[13px] font-medium whitespace-nowrap text-muted-foreground [scrollbar-width:none] sm:text-sm',
        '[&_a]:relative [&_a]:rounded-lg [&_a]:px-2.5 [&_a]:py-1 sm:[&_a]:px-3 sm:[&_a]:py-1.5 [&_a:focus-visible]:-outline-offset-2',
        '[&_a:hover]:bg-muted [&_a:hover]:text-foreground [&_a[aria-current=location]]:bg-primary/10 [&_a[aria-current=location]]:text-primary',
        className,
      )}
      {...props}
    />
  );
}

export function Actions({ className, ...props }: ComponentProps<'div'>) {
  return (
    <div
      data-slot="notebook-actions"
      className={cn('col-start-3 row-start-1 flex items-center gap-1 sm:gap-3', icons, className)}
      {...props}
    />
  );
}

export function Toolbar({ className, ...props }: ComponentProps<'div'>) {
  return (
    <div
      role="toolbar"
      aria-label="Notebook actions"
      data-slot="notebook-toolbar"
      className={cn(
        'mx-2 flex flex-nowrap items-center gap-1 overflow-x-auto rounded-full bg-muted px-1.5 py-1 text-[13px] font-medium whitespace-nowrap [scrollbar-width:none] sm:mx-4 sm:flex-wrap sm:overflow-visible sm:rounded-3xl sm:px-2 sm:py-1.5 sm:text-sm',
        className,
      )}
      {...props}
    />
  );
}

export function ToolbarItem({ className, ...props }: ComponentProps<'span'>) {
  return (
    <span
      data-slot="notebook-toolbar-item"
      className={cn('flex items-center gap-1.5 rounded-full px-2 py-1 sm:px-3', icons, className)}
      {...props}
    />
  );
}

export type ToolbarButtonProps = ComponentProps<'button'> & {
  active?: boolean;
};

export function ToolbarButton({ active, className, type = 'button', ...props }: ToolbarButtonProps) {
  return (
    <button
      type={type}
      data-slot="notebook-toolbar-button"
      data-state={active ? 'open' : 'closed'}
      className={cn(
        'inline-flex shrink-0 cursor-pointer items-center gap-1.5 rounded-full px-2 py-1 text-foreground transition-colors sm:px-2.5',
        'hover:bg-surface data-[state=open]:bg-surface data-popup-open:bg-surface',
        'disabled:pointer-events-none disabled:opacity-50',
        icons,
        className,
      )}
      {...props}
    />
  );
}

export function Body({ className, ...props }: ComponentProps<'div'>) {
  return (
    <div
      data-slot="notebook-body"
      className={cn('flex min-h-0 flex-1 gap-2 px-2 py-2 max-md:flex-col sm:px-4 md:gap-3 md:py-3', className)}
      {...props}
    />
  );
}

export function Rail({ className, ...props }: ComponentProps<'aside'>) {
  return (
    <aside
      aria-label="Notebook tools"
      data-slot="notebook-rail"
      className={cn(
        'flex h-fit shrink-0 items-center gap-1 rounded-2xl bg-muted px-1.5 py-1 text-muted-foreground max-md:w-full max-md:justify-between max-md:overflow-x-auto [scrollbar-width:none] md:w-fit md:flex-col md:gap-1.5 md:rounded-full md:p-2 [&_svg]:size-4 md:[&_svg]:size-5',
        className,
      )}
      {...props}
    />
  );
}

export type RailButtonProps = ComponentProps<'button'> & {
  active?: boolean;
};

export function RailButton({ active = false, className, type = 'button', ...props }: RailButtonProps) {
  return (
    <button
      type={type}
      data-slot="notebook-rail-button"
      data-state={active ? 'open' : 'closed'}
      aria-pressed={active}
      className={cn(
        'grid size-8 shrink-0 cursor-pointer place-items-center rounded-full text-muted-foreground transition-colors md:size-9',
        'hover:bg-surface hover:text-foreground',
        'data-[state=open]:bg-primary/15 data-[state=open]:text-primary',
        className,
      )}
      {...props}
    />
  );
}

export type PanelProps = ComponentProps<'aside'> & {
  open?: boolean;
};

export function Panel({ open = true, className, ...props }: PanelProps) {
  return (
    <aside
      data-slot="notebook-panel"
      data-state={open ? 'open' : 'closed'}
      hidden={!open}
      className={cn(
        'flex min-h-0 w-full shrink-0 flex-col overflow-hidden rounded-2xl border border-border bg-surface text-foreground max-md:max-h-[45dvh] max-md:group-has-[[data-slot=notebook-drawer][data-state=open]]/notebook:max-h-[26dvh] md:w-80 md:rounded-3xl',
        className,
      )}
      {...props}
    />
  );
}

export function PanelHeader({ className, ...props }: ComponentProps<'div'>) {
  return (
    <div
      data-slot="notebook-panel-header"
      className={cn('flex items-center justify-between gap-2 border-b border-border px-4 py-3', className)}
      {...props}
    />
  );
}

export function PanelTitle({ className, ...props }: ComponentProps<'h2'>) {
  return (
    <h2
      data-slot="notebook-panel-title"
      className={cn('truncate text-sm font-semibold tracking-tight text-foreground', className)}
      {...props}
    />
  );
}

export function PanelClose({ className, type = 'button', children, ...props }: ComponentProps<'button'>) {
  return (
    <button
      type={type}
      data-slot="notebook-panel-close"
      aria-label="Close panel"
      className={cn(
        'grid size-7 shrink-0 cursor-pointer place-items-center rounded-md text-muted-foreground transition-colors hover:bg-muted hover:text-foreground',
        icons,
        className,
      )}
      {...props}
    >
      {children ?? <X aria-hidden="true" />}
    </button>
  );
}

export function PanelBody({ className, ...props }: ComponentProps<'div'>) {
  return (
    <div
      data-slot="notebook-panel-body"
      className={cn('min-h-0 flex-1 overflow-y-auto p-3 text-sm', className)}
      {...props}
    />
  );
}

export function Canvas({ className, ...props }: ComponentProps<'main'>) {
  return (
    <main
      data-slot="notebook-canvas"
      className={cn(
        'min-h-0 min-w-0 flex-1 overflow-y-auto rounded-2xl bg-surface px-2 py-4 sm:rounded-3xl sm:px-6 sm:py-6',
        className,
      )}
      {...props}
    />
  );
}

export function Content({ className, ...props }: ComponentProps<'div'>) {
  return (
    <div
      data-slot="notebook-content"
      className={cn('mx-auto flex max-w-5xl flex-col gap-2.5 pb-16 sm:gap-3 sm:pb-24', className)}
      {...props}
    />
  );
}

export type DrawerProps = ComponentProps<'section'> & {
  open?: boolean;
};

export function Drawer({ open = true, className, ...props }: DrawerProps) {
  return (
    <section
      data-slot="notebook-drawer"
      data-state={open ? 'open' : 'closed'}
      hidden={!open}
      className={cn(
        'mx-2 mb-1.5 flex max-h-[38dvh] min-h-32 flex-col overflow-hidden rounded-2xl border border-border bg-surface text-foreground max-md:group-has-[[data-slot=notebook-panel][data-state=open]]/notebook:max-h-[24dvh] max-md:group-has-[[data-slot=notebook-panel][data-state=open]]/notebook:min-h-24 sm:mx-4 sm:mb-2 sm:max-h-64 sm:min-h-40',
        className,
      )}
      {...props}
    />
  );
}

export function DrawerHeader({ className, ...props }: ComponentProps<'div'>) {
  return (
    <div
      data-slot="notebook-drawer-header"
      className={cn('flex items-center justify-between gap-2 border-b border-border px-4 py-2', className)}
      {...props}
    />
  );
}

export function DrawerTitle({ className, ...props }: ComponentProps<'h2'>) {
  return (
    <h2
      data-slot="notebook-drawer-title"
      className={cn('flex items-center gap-2 text-xs font-semibold tracking-tight text-foreground', icons, className)}
      {...props}
    />
  );
}

export function DrawerClose({ className, type = 'button', children, ...props }: ComponentProps<'button'>) {
  return (
    <button
      type={type}
      data-slot="notebook-drawer-close"
      aria-label="Close drawer"
      className={cn(
        'grid size-6 shrink-0 cursor-pointer place-items-center rounded-md text-muted-foreground transition-colors hover:bg-muted hover:text-foreground',
        icons,
        className,
      )}
      {...props}
    >
      {children ?? <X aria-hidden="true" />}
    </button>
  );
}

export function DrawerBody({ className, ...props }: ComponentProps<'div'>) {
  return (
    <div
      data-slot="notebook-drawer-body"
      className={cn('min-h-0 flex-1 overflow-y-auto px-4 py-2.5 text-xs', className)}
      {...props}
    />
  );
}

export function Statusbar({ className, ...props }: ComponentProps<'footer'>) {
  return (
    <footer
      data-slot="notebook-statusbar"
      className={cn(
        'flex flex-wrap items-center gap-x-2.5 gap-y-1 px-3 pb-2 text-xs whitespace-nowrap text-muted-foreground sm:gap-x-4 sm:px-5 sm:pb-3 sm:text-sm',
        className,
      )}
      {...props}
    />
  );
}

export function StatusbarItem({ className, ...props }: ComponentProps<'span'>) {
  return (
    <span data-slot="notebook-statusbar-item" className={cn('flex items-center gap-2', icons, className)} {...props} />
  );
}

export type StatusbarButtonProps = ComponentProps<'button'> & {
  active?: boolean;
};

export function StatusbarButton({ active = false, className, type = 'button', ...props }: StatusbarButtonProps) {
  return (
    <button
      type={type}
      data-slot="notebook-statusbar-button"
      data-state={active ? 'open' : 'closed'}
      aria-pressed={active}
      className={cn(
        'inline-flex cursor-pointer items-center gap-1.5 rounded-md px-2 py-1 text-muted-foreground transition-colors',
        'hover:bg-muted hover:text-foreground',
        'data-[state=open]:bg-primary/10 data-[state=open]:text-primary',
        icons,
        className,
      )}
      {...props}
    />
  );
}
