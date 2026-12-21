import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@stopdividingbyfour/ui/components/dropdown-menu';
import * as ScrollNav from '@stopdividingbyfour/ui/components/scroll-nav';
import { focusRing, iconSvg } from '@stopdividingbyfour/ui/lib/styles';
import { cn } from '@stopdividingbyfour/ui/lib/utils';
import { ListTree } from 'lucide-react';
import { useRef, type ComponentProps } from 'react';

const frameRadius = 'rounded-2xl sm:rounded-3xl';

type NotebookLink = { id: string; label: string };
export type NotebookSection = NotebookLink & { topics?: readonly NotebookLink[] };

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
        'col-span-full row-start-2 flex gap-1 scroll-px-1 overflow-x-auto bg-toolbar p-1 text-[13px]/4 font-medium whitespace-nowrap [scrollbar-width:none] sm:text-sm',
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

function Contents({ sections, current }: Pick<SectionMenuProps, 'sections'> & { current: string | undefined }) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        className={cn(
          'flex shrink-0 cursor-pointer items-center gap-2 rounded-full px-2.5 text-sm font-medium hover:bg-foreground/10 data-popup-open:bg-primary/15 data-popup-open:text-primary sm:px-3',
          focusRing,
          'focus-visible:ring-inset',
        )}
      >
        <ListTree className="size-4" aria-hidden="true" />
        <span className="max-sm:sr-only">Contents</span>
      </DropdownMenuTrigger>
      <DropdownMenuContent
        align="end"
        sideOffset={8}
        aria-label="Contents"
        className="w-80 max-w-[calc(100vw-2rem)] rounded-xl p-1.5"
      >
        {sections.map((section) => (
          <DropdownMenuGroup key={section.id} aria-label={section.label} className="not-first:mt-1">
            {[section, ...(section.topics ?? [])].map(({ id, label }) => (
              <DropdownMenuItem
                key={id}
                render={<a href={`#${encodeURIComponent(id)}`} />}
                aria-current={id === current ? 'location' : undefined}
                className={cn(
                  'cursor-pointer px-2.5 py-1.5 leading-5 aria-[current=location]:bg-primary/15 aria-[current=location]:text-primary',
                  id === section.id ? 'font-semibold' : 'pl-7 text-[13px] text-muted-foreground',
                )}
              >
                {label}
              </DropdownMenuItem>
            ))}
          </DropdownMenuGroup>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

export function SectionMenu({ sections, className, ...props }: SectionMenuProps) {
  const menuRef = useRef<HTMLElement>(null);
  const spy = ScrollNav.useScrollSpy({
    ids: sections.flatMap(({ id, topics = [] }) => [id, ...topics.map((topic) => topic.id)]),
    getContainer: () =>
      menuRef.current?.closest('[data-slot="notebook"]')?.querySelector<HTMLElement>('[data-slot="notebook-canvas"]') ??
      null,
    getContent: (container) => container.querySelector('[data-slot="notebook-content"]'),
  });
  const active = sections.find(({ id, topics }) => id === spy.value || topics?.some((topic) => topic.id === spy.value));

  return (
    <div className={cn(frameRadius, 'col-span-full row-start-2 flex min-w-0 items-stretch bg-toolbar p-1', className)}>
      <ScrollNav.Root
        ref={menuRef}
        data-slot="notebook-menu"
        aria-label="Notebook sections"
        className="min-w-0 flex-1 p-0 text-[13px]/4 sm:text-sm"
        value={active?.id}
        onValueChange={spy.onValueChange}
        {...props}
      >
        {sections.map(({ id, label }) => (
          <ScrollNav.Link key={id} value={id} className="px-2.5 py-1 sm:px-3 sm:py-1.5">
            {label}
          </ScrollNav.Link>
        ))}
      </ScrollNav.Root>
      <span aria-hidden="true" className="mx-1 my-1 w-px shrink-0 bg-border" />
      <Contents sections={sections} current={spy.value} />
    </div>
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
