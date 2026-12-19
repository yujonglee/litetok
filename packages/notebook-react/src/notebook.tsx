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
        'grid grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-x-3 gap-y-2 px-4 pt-3 pb-2 sm:gap-x-4 sm:px-5',
        className,
      )}
      {...props}
    />
  );
}

export function Heading({ className, ...props }: ComponentProps<'div'>) {
  return <div data-slot="notebook-heading" className={cn('min-w-0 max-xl:contents', className)} {...props} />;
}

export function Title({ className, ...props }: ComponentProps<'div'>) {
  return (
    <div
      data-slot="notebook-title"
      className={cn('flex min-w-0 items-center gap-3 text-base sm:text-lg [&>span]:truncate', icons, className)}
      {...props}
    />
  );
}

export function Menu({ className, ...props }: ComponentProps<'nav'>) {
  return (
    <nav
      data-slot="notebook-menu"
      className={cn(
        'flex flex-wrap gap-x-5 gap-y-1 text-sm text-foreground max-xl:col-span-full max-xl:row-start-2 xl:mt-0.5 [&_a]:whitespace-nowrap [&_a:hover]:text-primary',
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
      className={cn('col-start-3 row-start-1 flex items-center gap-2.5', icons, className)}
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
