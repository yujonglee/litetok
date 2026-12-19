import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@litetok/ui/components/dropdown-menu';
import { Tooltip, TooltipContent, TooltipTrigger } from '@litetok/ui/components/tooltip';
import { cn } from '@litetok/ui/lib/utils';
import { ArrowDown, ArrowUp, EllipsisVertical, Link, Pencil, Trash2 } from 'lucide-react';
import { AnimatePresence, type HTMLMotionProps } from 'motion/react';
import * as m from 'motion/react-m';
import { useRef, useState } from 'react';
import { useCopyToClipboard, useTimeout } from 'usehooks-ts';
import { MotionProvider, quickFade, snappySpring } from './motion.tsx';

export type CellToolbarProps = Omit<HTMLMotionProps<'div'>, 'children'> & {
  copyText?: string;
};

const slot = 'grid size-6 place-items-center rounded';
const action = cn(
  slot,
  'cursor-pointer hover:bg-card hover:text-foreground data-popup-open:bg-card data-popup-open:text-foreground',
);

// Acts on the cell it sits in: the link points at that cell's `id`, and the copied text is
// `copyText` or, without it, what the cell shows.
export function Toolbar({ copyText, className, ...props }: CellToolbarProps) {
  const ref = useRef<HTMLDivElement>(null);
  const [status, setStatus] = useState<'Copied' | 'Copy failed'>();
  const [, write] = useCopyToClipboard();
  useTimeout(() => setStatus(undefined), status ? 1500 : null);

  const cell = () => ref.current?.closest<HTMLElement>('[data-slot=cell]');
  const copy = async (text: string) => setStatus((await write(text)) ? 'Copied' : 'Copy failed');
  const copyLink = () => {
    const url = new URL(location.href);
    url.hash = cell()?.id ?? '';
    return copy(url.href);
  };
  const copyCell = () => copy(copyText ?? cell()?.querySelector<HTMLElement>('[data-slot=cell-body]')?.innerText ?? '');

  return (
    <MotionProvider>
      <m.div
        ref={ref}
        layout
        transition={snappySpring}
        data-slot="cell-toolbar"
        className={cn(
          'absolute -top-3.5 right-3 z-10 flex items-center gap-1 rounded-md border border-border bg-muted px-1.5 py-0.5 text-muted-foreground shadow-md [&_svg]:size-4',
          // Keep the actions in the tab order even in cells with no other focusable content.
          'pointer-events-none opacity-0 group-hover/cell:pointer-events-auto group-hover/cell:opacity-100',
          'group-focus-within/cell:pointer-events-auto group-focus-within/cell:opacity-100 has-data-popup-open:pointer-events-auto has-data-popup-open:opacity-100',
          className,
        )}
        {...props}
      >
        <AnimatePresence mode="popLayout">
          {status && (
            <m.span
              key={status}
              layout
              role="status"
              initial={{ opacity: 0, scale: 0.9 }}
              animate={{ opacity: 1, scale: 1 }}
              exit={{ opacity: 0, scale: 0.9 }}
              transition={quickFade}
              className="px-1 font-mono text-xs text-foreground"
            >
              {status}
            </m.span>
          )}
        </AnimatePresence>
        <span aria-hidden="true" className={slot}>
          <ArrowUp />
        </span>
        <span aria-hidden="true" className={slot}>
          <ArrowDown />
        </span>
        <Tooltip>
          <TooltipTrigger
            render={<button type="button" aria-label="Copy link to cell" className={action} onClick={copyLink} />}
          >
            <Link />
          </TooltipTrigger>
          <TooltipContent>Copy link to cell</TooltipContent>
        </Tooltip>
        <span aria-hidden="true" className={slot}>
          <Pencil />
        </span>
        <span aria-hidden="true" className={slot}>
          <Trash2 />
        </span>
        <DropdownMenu>
          <Tooltip>
            <TooltipTrigger
              render={
                <DropdownMenuTrigger
                  render={<button type="button" aria-label="More cell actions" className={action} />}
                />
              }
            >
              <EllipsisVertical />
            </TooltipTrigger>
            <TooltipContent>More cell actions</TooltipContent>
          </Tooltip>
          <DropdownMenuContent align="end" className="min-w-44">
            <DropdownMenuItem onClick={copyLink}>Copy link to cell</DropdownMenuItem>
            <DropdownMenuItem onClick={copyCell}>Copy cell</DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </m.div>
    </MotionProvider>
  );
}
