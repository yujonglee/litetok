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
        'grid grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-2 p-2 sm:gap-x-3 sm:px-4 sm:pt-3',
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

export function Body({ className, ...props }: ComponentProps<'div'>) {
  return (
    <div
      data-slot="notebook-body"
      className={cn(
        'mx-2 mb-2 flex min-h-0 flex-1 flex-col overflow-hidden rounded-2xl bg-surface sm:mx-4 sm:mb-4 sm:rounded-3xl',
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
      className={cn('min-h-0 min-w-0 flex-1 overflow-y-auto px-2 py-4 sm:px-6 sm:py-6', className)}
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
