import { snappySpring } from '@litetok/ui/lib/motion';
import { cn, cva, type VariantProps } from '@litetok/ui/lib/utils';
import { Play } from 'lucide-react';
import type { HTMLMotionProps } from 'motion/react';
import * as m from 'motion/react-m';
import type { ComponentProps } from 'react';

export function Root({ className, ...props }: ComponentProps<'section'>) {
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

export function Gutter({ className, ...props }: ComponentProps<'div'>) {
  return (
    <div
      data-slot="cell-gutter"
      aria-hidden="true"
      className={cn('font-mono text-xs text-muted-foreground max-sm:pl-1 sm:pt-3 sm:text-right', className)}
      {...props}
    />
  );
}

export const cellBodyVariants = cva('relative min-w-0 rounded-lg transition-colors sm:col-start-2', {
  variants: {
    variant: {
      frame: 'border border-border group-focus-within/cell:border-primary! group-hover/cell:border-border-strong',
      plain: 'border border-transparent group-focus-within/cell:border-primary! group-hover/cell:border-border',
      bare: '',
    },
  },
  defaultVariants: {
    variant: 'frame',
  },
});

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

export { Toolbar, type CellToolbarProps } from './cell-toolbar.tsx';

export function Prose({ className, ...props }: ComponentProps<'div'>) {
  return <div data-slot="cell-prose" className={cn('px-2 py-3', className)} {...props} />;
}

export function Source({ className, ...props }: ComponentProps<'div'>) {
  return (
    <div data-slot="cell-source" className={cn('flex items-start gap-2 px-2.5 py-2 sm:gap-3', className)} {...props} />
  );
}

export function RunButton({ className, ...props }: Omit<HTMLMotionProps<'button'>, 'children' | 'type'>) {
  return (
    <m.button
      type="button"
      data-slot="cell-run-button"
      aria-label="Run cell"
      whileHover={{ scale: 1.05 }}
      whileTap={{ scale: 0.92 }}
      transition={snappySpring}
      className={cn(
        'grid size-7 shrink-0 cursor-pointer place-items-center rounded-full bg-primary text-primary-foreground hover:bg-primary/85 disabled:cursor-progress disabled:opacity-60',
        className,
      )}
      {...props}
    >
      <Play className="ml-0.5 size-3.5 fill-current" />
    </m.button>
  );
}

export function Output({ className, ...props }: ComponentProps<'div'>) {
  return (
    <div
      data-slot="cell-output"
      className={cn('border-t border-divider px-2.5 py-2 sm:pl-12.5', className)}
      {...props}
    />
  );
}
