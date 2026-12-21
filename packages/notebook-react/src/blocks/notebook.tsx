import * as ScrollNav from '@stopdividingbyfour/ui/components/scroll-nav';
import { iconSvg } from '@stopdividingbyfour/ui/lib/styles';
import { cn, mergeRefs } from '@stopdividingbyfour/ui/lib/utils';
import { useRef, type ComponentProps } from 'react';

const frameRadius = 'rounded-2xl sm:rounded-3xl';

export type NotebookSection = { id: string; label: string };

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
        'grid grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-2 p-2 sm:gap-x-3 sm:px-3 sm:pt-4',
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
        'flex min-w-0 items-center gap-2 text-base font-medium tracking-tight sm:gap-3 sm:text-lg [&>span]:truncate',
        iconSvg,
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
        frameRadius,
        'col-span-full row-start-2 flex gap-1 scroll-px-1 overflow-x-auto bg-toolbar p-1 text-[13px]/4 font-medium whitespace-nowrap no-scrollbar sm:text-sm',
        '[&_a]:relative [&_a]:rounded-full [&_a]:px-2.5 [&_a]:py-1 sm:[&_a]:px-3 sm:[&_a]:py-1.5 [&_a:focus-visible]:-outline-offset-2',
        '[&_a:not([aria-current]):hover]:bg-foreground/10 [&_a[aria-current=location]]:text-primary',
        className,
      )}
      {...props}
    />
  );
}

export type SectionMenuProps = Omit<ScrollNav.RootProps, 'value' | 'defaultValue' | 'onValueChange' | 'children'> & {
  sections: readonly NotebookSection[];
};

export function SectionMenu({ sections, className, ref, ...props }: SectionMenuProps) {
  const menuRef = useRef<HTMLElement>(null);
  const spy = ScrollNav.useScrollSpy({
    ids: sections.map(({ id }) => id),
    getContainer: () =>
      menuRef.current?.closest('[data-slot="notebook"]')?.querySelector<HTMLElement>('[data-slot="notebook-canvas"]') ??
      null,
    getContent: (container) => container.querySelector('[data-slot="notebook-content"]'),
  });

  return (
    <ScrollNav.Root
      ref={mergeRefs(menuRef, ref)}
      data-slot="notebook-menu"
      aria-label="Notebook sections"
      className={cn(frameRadius, 'col-span-full row-start-2 text-[13px]/4 sm:text-sm', className)}
      {...spy}
      {...props}
    >
      {sections.map(({ id, label }) => (
        <ScrollNav.Link key={id} value={id} className="px-2.5 py-1 sm:px-3 sm:py-1.5">
          {label}
        </ScrollNav.Link>
      ))}
    </ScrollNav.Root>
  );
}

export function Actions({ className, ...props }: ComponentProps<'div'>) {
  return (
    <div
      data-slot="notebook-actions"
      className={cn('col-start-3 row-start-1 flex items-center gap-1 sm:gap-3', iconSvg, className)}
      {...props}
    />
  );
}

export function Body({ className, ...props }: ComponentProps<'div'>) {
  return (
    <div
      data-slot="notebook-body"
      className={cn(
        frameRadius,
        'mx-2 mb-2 flex min-h-0 flex-1 flex-col overflow-hidden bg-surface sm:mx-3 sm:mb-3',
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
      className={cn('mx-auto flex max-w-6xl flex-col gap-2.5 pb-16 sm:gap-3 sm:pb-24', className)}
      {...props}
    />
  );
}
