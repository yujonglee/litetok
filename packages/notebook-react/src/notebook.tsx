import { cn } from '@litetok/ui/lib/utils';
import type { ComponentProps } from 'react';

const icons = "[&_svg]:shrink-0 [&_svg:not([class*='size-'])]:size-4";

export function Root({ className, ...props }: ComponentProps<'div'>) {
  return (
    <div
      data-slot="notebook"
      className={cn('flex h-dvh flex-col overflow-hidden bg-background text-foreground', className)}
      {...props}
    />
  );
}

export function Header({ className, ...props }: ComponentProps<'header'>) {
  return (
    <header
      data-slot="notebook-header"
      className={cn(
        'grid grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-x-2 gap-y-2 px-3 py-2 sm:gap-x-3 sm:px-5 sm:pt-3',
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
        'flex min-w-0 items-center gap-3 text-base font-semibold tracking-tight sm:text-lg [&>span]:truncate',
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
        'col-span-full row-start-2 flex gap-1 overflow-x-auto text-sm font-medium whitespace-nowrap text-muted-foreground [scrollbar-width:none]',
        '[&_a]:relative [&_a]:rounded-lg [&_a]:px-3 [&_a]:py-1.5 [&_a:focus-visible]:-outline-offset-2',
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
      data-slot="notebook-toolbar"
      className={cn(
        'mx-3 flex flex-wrap items-center gap-1 rounded-3xl bg-muted px-2 py-1.5 text-sm font-medium whitespace-nowrap sm:mx-4',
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

export function Body({ className, ...props }: ComponentProps<'div'>) {
  return (
    <div
      data-slot="notebook-body"
      className={cn('flex min-h-0 flex-1 gap-3 px-3 py-3 max-md:flex-col sm:px-4', className)}
      {...props}
    />
  );
}

export function Rail({ className, ...props }: ComponentProps<'aside'>) {
  return (
    <aside
      data-slot="notebook-rail"
      className={cn(
        'flex h-fit gap-5 rounded-full bg-muted text-muted-foreground max-md:w-fit max-md:px-5 max-md:py-2.5 md:flex-col md:px-3 md:py-5 [&_svg]:size-5',
        className,
      )}
      {...props}
    />
  );
}

export function Canvas({ className, ...props }: ComponentProps<'main'>) {
  return (
    <main
      data-slot="notebook-canvas"
      className={cn('min-h-0 min-w-0 flex-1 overflow-y-auto rounded-3xl bg-surface px-2 py-6 sm:px-6', className)}
      {...props}
    />
  );
}

export function Content({ className, ...props }: ComponentProps<'div'>) {
  return (
    <div
      data-slot="notebook-content"
      className={cn('mx-auto flex max-w-5xl flex-col gap-3 pb-24', className)}
      {...props}
    />
  );
}

export function Statusbar({ className, ...props }: ComponentProps<'footer'>) {
  return (
    <footer
      data-slot="notebook-statusbar"
      className={cn(
        'flex flex-wrap items-center gap-x-6 gap-y-1 px-5 pb-3 text-sm whitespace-nowrap text-muted-foreground',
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
