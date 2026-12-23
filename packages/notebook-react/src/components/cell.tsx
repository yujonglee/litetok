import { snappySpring } from '@stopdividingbyfour/ui/lib/motion';
import { focusRing } from '@stopdividingbyfour/ui/lib/styles';
import { cn, cva, type VariantProps } from '@stopdividingbyfour/ui/lib/utils';
import { Play } from 'lucide-react';
import type { HTMLMotionProps } from 'motion/react';
import * as m from 'motion/react-m';
import type { ComponentProps } from 'react';

export type CellRootProps = ComponentProps<'section'>;

export function Root({ className, ...props }: CellRootProps) {
  return (
    <section
      data-slot="cell"
      tabIndex={-1}
      className={cn(
        'group/cell relative grid scroll-mt-4 grid-cols-[minmax(0,1fr)] gap-1 outline-none sm:scroll-mt-6 sm:grid-cols-[3rem_minmax(0,1fr)] sm:gap-2',
        className,
      )}
      {...props}
    />
  );
}

export type CellGutterProps = ComponentProps<'div'>;

export function Gutter({ className, ...props }: CellGutterProps) {
  return (
    <div
      data-slot="cell-gutter"
      aria-hidden="true"
      className={cn(
        'font-mono text-xs text-muted-foreground transition-colors group-focus-within/cell:text-primary max-sm:pl-1 sm:pt-3 sm:text-right',
        className,
      )}
      {...props}
    />
  );
}

export const cellBodyVariants = cva(
  'relative min-w-0 rounded-lg transition-[border-color,box-shadow,background-color] sm:col-start-2',
  {
    variants: {
      variant: {
        editable: [
          'border border-border',
          'before:pointer-events-none before:absolute before:inset-y-px before:left-0 before:z-1 before:w-[3px] before:rounded-l-[calc(var(--radius)-1px)] before:bg-primary/45 before:transition-colors',
          'group-hover/cell:border-primary/60 group-hover/cell:before:bg-primary/80',
          'group-focus-within/cell:border-ring! group-focus-within/cell:ring-1 group-focus-within/cell:ring-ring/25 group-focus-within/cell:before:bg-primary',
          'has-[[data-slot=code-editor]:focus-within]:ring-2 has-[[data-slot=code-editor]:focus-within]:ring-ring/35',
        ],
        frame:
          'border border-border group-focus-within/cell:border-muted-foreground/50! group-hover/cell:border-muted-foreground/50',
        plain:
          'border border-transparent group-focus-within/cell:border-muted-foreground/50! group-hover/cell:border-border',
        bare: '',
      },
    },
    defaultVariants: {
      variant: 'frame',
    },
  },
);

export type CellBodyProps = ComponentProps<'div'> & VariantProps<typeof cellBodyVariants>;

export function Body({ variant = 'frame', className, ...props }: CellBodyProps) {
  return (
    <div
      data-slot="cell-body"
      data-variant={variant ?? 'frame'}
      className={cn(cellBodyVariants({ variant }), className)}
      {...props}
    />
  );
}

export type CellContentProps = ComponentProps<'div'>;

// Clips its children to the body's rounded corners. Keep the toolbar outside it: the toolbar overhangs the body.
export function Content({ className, ...props }: CellContentProps) {
  return (
    <div
      data-slot="cell-content"
      className={cn('min-w-0 overflow-hidden rounded-[calc(var(--radius)-1px)]', className)}
      {...props}
    />
  );
}

export type CellHeaderProps = ComponentProps<'div'>;

// A bar of controls along the top edge. The toolbar moves up to clear it.
export function Header({ className, ...props }: CellHeaderProps) {
  return (
    <div
      data-slot="cell-header"
      className={cn(
        'flex flex-wrap items-center justify-between gap-2 border-b border-border bg-muted/50 px-3.5 py-2.5',
        className,
      )}
      {...props}
    />
  );
}

export { Toolbar, type CellToolbarProps } from './cell-toolbar.tsx';

export type CellProseProps = ComponentProps<'div'>;

export function Prose({ className, ...props }: CellProseProps) {
  return <div data-slot="cell-prose" className={cn('px-2 py-3', className)} {...props} />;
}

export type CellSourceProps = ComponentProps<'div'>;

export function Source({ className, ...props }: CellSourceProps) {
  return (
    <div
      data-slot="cell-source"
      className={cn(
        'relative flex items-start gap-2 rounded-t-[calc(var(--radius)-1px)] bg-muted/50 py-2.5 pr-2.5 pl-3.5 transition-colors last:rounded-b-[calc(var(--radius)-1px)] focus-within:bg-muted sm:gap-3',
        className,
      )}
      {...props}
    />
  );
}

export type CellRunButtonProps = Omit<HTMLMotionProps<'button'>, 'children' | 'type'>;

export function RunButton({ className, ...props }: CellRunButtonProps) {
  const inert = props['aria-disabled'] === true;
  return (
    <m.button
      type="button"
      data-slot="cell-run-button"
      aria-label="Run cell"
      whileHover={inert ? undefined : { scale: 1.05 }}
      whileTap={inert ? undefined : { scale: 0.92 }}
      transition={snappySpring}
      className={cn(
        'grid size-7 shrink-0 cursor-pointer place-items-center rounded-full bg-primary text-primary-foreground hover:bg-primary/85 disabled:cursor-progress disabled:opacity-60 aria-disabled:cursor-progress aria-disabled:opacity-60 aria-disabled:hover:bg-primary',
        focusRing,
        // The ring has the button's own color, so a gap keeps it visible.
        'focus-visible:ring-offset-2 focus-visible:ring-offset-background',
        className,
      )}
      {...props}
    >
      <Play aria-hidden="true" className="ml-0.5 size-3.5 fill-current" />
    </m.button>
  );
}

export type CellOutputProps = ComponentProps<'div'>;

export function Output({ className, ...props }: CellOutputProps) {
  return (
    <div
      data-slot="cell-output"
      className={cn('border-t border-border px-2.5 py-2 sm:pl-12.5', className)}
      {...props}
    />
  );
}
