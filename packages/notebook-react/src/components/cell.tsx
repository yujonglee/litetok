import { cn } from '@litetok/ui/lib/utils';
import { Play } from 'lucide-react';
import type { HTMLMotionProps } from 'motion/react';
import * as m from 'motion/react-m';
import type { ComponentProps } from 'react';
import { snappySpring } from '@litetok/ui/lib/motion';

export function Root({ className, ...props }: ComponentProps<'section'>) {
  return (
    <section
      data-slot="cell"
      tabIndex={-1}
      className={cn(
        'group/cell relative grid scroll-mt-6 grid-cols-[minmax(0,1fr)] gap-2 outline-none sm:grid-cols-[3rem_minmax(0,1fr)]',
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

export type CellBodyProps = ComponentProps<'div'> & {
  variant?: 'frame' | 'plain' | 'bare';
};

export function Body({ variant = 'frame', className, ...props }: CellBodyProps) {
  return (
    <div
      data-slot="cell-body"
      data-variant={variant}
      className={cn(
        'relative min-w-0 rounded-lg border border-transparent transition-colors sm:col-start-2',
        'data-[variant=frame]:border-border-strong data-[variant=frame]:bg-card',
        'data-[variant=plain]:group-hover/cell:border-border',
        'data-[variant=bare]:border-0',
        'not-data-[variant=bare]:group-focus-within/cell:border-primary not-data-[variant=bare]:group-focus/cell:border-primary',
        className,
      )}
      {...props}
    />
  );
}

export { Toolbar, type CellToolbarProps } from './cell-toolbar.tsx';

export function Prose({ className, ...props }: ComponentProps<'div'>) {
  return <div data-slot="cell-prose" className={cn('px-4 py-3', className)} {...props} />;
}

export function Source({ className, ...props }: ComponentProps<'div'>) {
  return (
    <div
      data-slot="cell-source"
      className={cn(
        'flex items-start gap-3 rounded-lg border border-border-strong bg-card px-3 py-2.5 transition-colors group-focus-within/cell:border-primary group-focus/cell:border-primary',
        className,
      )}
      {...props}
    />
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
  return <div data-slot="cell-output" className={cn('px-3 pt-4 pb-2 sm:pl-13', className)} {...props} />;
}
