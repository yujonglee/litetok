import { buttonVariants } from '@stopdividingbyfour/ui/components/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@stopdividingbyfour/ui/components/dropdown-menu';
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from '@stopdividingbyfour/ui/components/tooltip';
import { cn, mergeRefs } from '@stopdividingbyfour/ui/lib/utils';
import {
  ArrowDown,
  ArrowUp,
  ChevronsDownUp,
  ChevronsUpDown,
  EllipsisVertical,
  Link,
  Pencil,
  RotateCcw,
} from 'lucide-react';
import { AnimatePresence, type HTMLMotionProps } from 'motion/react';
import * as m from 'motion/react-m';
import { useRef, useState } from 'react';
import { useCopyToClipboard, useTimeout } from 'usehooks-ts';
import { MotionProvider, quickFade } from '@stopdividingbyfour/ui/lib/motion';

export type CellToolbarProps = Omit<HTMLMotionProps<'div'>, 'children'> & {
  copyText?: string;
  codeCollapsed?: boolean;
  editing?: boolean;
  modified?: boolean;
  onToggleCode?: () => void;
  onEdit?: () => void;
  onReset?: () => void;
};

const action = cn(
  buttonVariants({ variant: 'ghost', size: 'icon-xs' }),
  'cursor-pointer rounded text-muted-foreground hover:bg-muted hover:text-foreground dark:hover:bg-muted data-popup-open:bg-muted data-popup-open:text-foreground [&_svg:not([class*="size-"])]:size-4',
);

const badgeMotion = {
  initial: { opacity: 0, scale: 0.9 },
  animate: { opacity: 1, scale: 1 },
  exit: { opacity: 0, scale: 0.9 },
  transition: quickFade,
} as const;

// Acts on the cell it sits in: the link points at that cell's `id`, and the copied text is
// `copyText` or, without it, what the cell shows.
export function Toolbar({
  copyText,
  codeCollapsed,
  editing,
  modified,
  onToggleCode,
  onEdit,
  onReset,
  className,
  ref,
  ...props
}: CellToolbarProps) {
  const toolbarRef = useRef<HTMLDivElement>(null);
  const [status, setStatus] = useState<'Copied' | 'Copy failed' | 'Reset'>();
  const [, write] = useCopyToClipboard();
  useTimeout(() => setStatus(undefined), status ? 1500 : null);

  const cell = () => toolbarRef.current?.closest<HTMLElement>('[data-slot=cell]');
  const copy = async (text: string) => setStatus((await write(text)) ? 'Copied' : 'Copy failed');
  const copyLink = () => {
    const url = new URL(location.href);
    url.hash = cell()?.id ?? '';
    return copy(url.href);
  };
  const copyCell = () => copy(copyText ?? cell()?.querySelector<HTMLElement>('[data-slot=cell-body]')?.innerText ?? '');

  const focusAdjacentCell = (offset: -1 | 1) => {
    const current = cell();
    if (!current) return;
    const root = current.closest('[data-slot="notebook"]') ?? document;
    const cells = Array.from(root.querySelectorAll<HTMLElement>('[data-slot="cell"]'));
    const target = cells[cells.indexOf(current) + offset];
    target?.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
    target?.focus({ preventScroll: true });
  };

  const handleReset = () => {
    onReset?.();
    setStatus('Reset');
  };

  return (
    <MotionProvider>
      <TooltipProvider delay={200}>
        <m.div
          ref={mergeRefs(toolbarRef, ref)}
          role="toolbar"
          aria-label="Cell actions"
          data-slot="cell-toolbar"
          className={cn(
            'absolute -top-4 right-3 z-10 flex items-center gap-1 rounded-lg bg-popover px-1.5 py-1 text-muted-foreground shadow-sm ring-1 ring-border [&_svg]:size-4',
            'group-has-data-[slot=cell-header]/cell:-top-7',
            // Keep the actions in the tab order even in cells with no other focusable content.
            'pointer-events-none opacity-0 group-hover/cell:pointer-events-auto group-hover/cell:opacity-100',
            'group-focus-within/cell:pointer-events-auto group-focus-within/cell:opacity-100 has-data-popup-open:pointer-events-auto has-data-popup-open:opacity-100',
            className,
          )}
          {...props}
        >
          {/* Keep the actions anchored on the right when a press blurs the editor. */}
          <AnimatePresence mode="wait">
            {status ? (
              <m.span key={status} role="status" {...badgeMotion} className="px-1 font-mono text-xs text-foreground">
                {status}
              </m.span>
            ) : (
              editing && (
                <m.span
                  key="editing"
                  {...badgeMotion}
                  className="inline-flex items-center gap-1.5 rounded bg-primary/15 px-1.5 py-0.5 font-mono text-[11px] font-medium text-primary"
                >
                  <span aria-hidden="true" className="size-1.5 rounded-full bg-primary" />
                  Editing
                </m.span>
              )
            )}
          </AnimatePresence>
          <Tooltip>
            <TooltipTrigger
              render={
                <button
                  type="button"
                  aria-label="Previous cell"
                  className={action}
                  onClick={() => focusAdjacentCell(-1)}
                />
              }
            >
              <ArrowUp aria-hidden="true" />
            </TooltipTrigger>
            <TooltipContent>Previous cell</TooltipContent>
          </Tooltip>
          <Tooltip>
            <TooltipTrigger
              render={
                <button type="button" aria-label="Next cell" className={action} onClick={() => focusAdjacentCell(1)} />
              }
            >
              <ArrowDown aria-hidden="true" />
            </TooltipTrigger>
            <TooltipContent>Next cell</TooltipContent>
          </Tooltip>
          <Tooltip>
            <TooltipTrigger
              render={<button type="button" aria-label="Copy link to cell" className={action} onClick={copyLink} />}
            >
              <Link aria-hidden="true" />
            </TooltipTrigger>
            <TooltipContent>Copy link to cell</TooltipContent>
          </Tooltip>
          {onToggleCode && (
            <Tooltip>
              <TooltipTrigger
                render={
                  <button
                    type="button"
                    aria-label={codeCollapsed ? 'Show code' : 'Hide code'}
                    aria-expanded={!codeCollapsed}
                    className={action}
                    onClick={onToggleCode}
                  />
                }
              >
                {codeCollapsed ? <ChevronsUpDown aria-hidden="true" /> : <ChevronsDownUp aria-hidden="true" />}
              </TooltipTrigger>
              <TooltipContent>{codeCollapsed ? 'Show code' : 'Hide code'}</TooltipContent>
            </Tooltip>
          )}
          {onEdit && (
            <Tooltip>
              <TooltipTrigger
                render={
                  <button
                    type="button"
                    aria-label="Edit cell"
                    data-state={editing ? 'active' : 'inactive'}
                    className={cn(
                      action,
                      'data-[state=active]:bg-primary/15 data-[state=active]:text-primary data-[state=active]:hover:bg-primary/20 data-[state=active]:hover:text-primary dark:data-[state=active]:hover:bg-primary/20',
                    )}
                    onClick={onEdit}
                  />
                }
              >
                <Pencil aria-hidden="true" />
              </TooltipTrigger>
              <TooltipContent>{editing ? 'Editing cell' : 'Edit cell'}</TooltipContent>
            </Tooltip>
          )}
          {onReset && (
            <Tooltip>
              <TooltipTrigger
                render={
                  <button
                    type="button"
                    aria-label="Reset cell"
                    className={cn(action, modified && 'text-primary hover:text-primary')}
                    onClick={handleReset}
                  />
                }
              >
                <RotateCcw aria-hidden="true" />
              </TooltipTrigger>
              <TooltipContent>{modified ? 'Reset modified cell' : 'Reset cell'}</TooltipContent>
            </Tooltip>
          )}
          <DropdownMenu>
            <Tooltip>
              <TooltipTrigger
                render={
                  <DropdownMenuTrigger
                    render={<button type="button" aria-label="More cell actions" className={action} />}
                  />
                }
              >
                <EllipsisVertical aria-hidden="true" />
              </TooltipTrigger>
              <TooltipContent>More cell actions</TooltipContent>
            </Tooltip>
            <DropdownMenuContent align="end" className="min-w-44">
              <DropdownMenuItem onClick={copyLink}>Copy link to cell</DropdownMenuItem>
              <DropdownMenuItem onClick={copyCell}>Copy cell</DropdownMenuItem>
              {onToggleCode && (
                <DropdownMenuItem onClick={onToggleCode}>{codeCollapsed ? 'Show code' : 'Hide code'}</DropdownMenuItem>
              )}
              {onReset && <DropdownMenuSeparator />}
              {onReset && <DropdownMenuItem onClick={handleReset}>Reset cell</DropdownMenuItem>}
            </DropdownMenuContent>
          </DropdownMenu>
        </m.div>
      </TooltipProvider>
    </MotionProvider>
  );
}
