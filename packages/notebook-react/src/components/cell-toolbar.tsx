import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@litetok/ui/components/dropdown-menu';
import { Tooltip, TooltipContent, TooltipTrigger } from '@litetok/ui/components/tooltip';
import { cn } from '@litetok/ui/lib/utils';
import {
  ArrowDown,
  ArrowUp,
  ChevronsDownUp,
  ChevronsUpDown,
  EllipsisVertical,
  Link,
  Pencil,
  RotateCcw,
  Trash2,
} from 'lucide-react';
import { AnimatePresence, type HTMLMotionProps } from 'motion/react';
import * as m from 'motion/react-m';
import { useRef, useState } from 'react';
import { useCopyToClipboard, useTimeout } from 'usehooks-ts';
import { MotionProvider, quickFade, snappySpring } from '@litetok/ui/lib/motion';
import { focusAdjacentCell } from '../workbench.ts';

export type CellToolbarProps = Omit<HTMLMotionProps<'div'>, 'children'> & {
  copyText?: string;
  codeCollapsed?: boolean;
  onToggleCode?: () => void;
  onMoveUp?: () => void;
  onMoveDown?: () => void;
  onEdit?: () => void;
  onReset?: () => void;
  onDelete?: () => void;
};

const slot = 'grid size-6 place-items-center rounded';
const action = cn(
  slot,
  'cursor-pointer hover:bg-card hover:text-foreground data-popup-open:bg-card data-popup-open:text-foreground',
);

// Acts on the cell it sits in: the link points at that cell's `id`, and the copied text is
// `copyText` or, without it, what the cell shows.
export function Toolbar({
  copyText,
  codeCollapsed,
  onToggleCode,
  onMoveUp,
  onMoveDown,
  onEdit,
  onReset,
  onDelete,
  className,
  ...props
}: CellToolbarProps) {
  const ref = useRef<HTMLDivElement>(null);
  const [status, setStatus] = useState<'Copied' | 'Copy failed' | 'Reset'>();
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

  const handleUp = () => {
    if (onMoveUp) onMoveUp();
    else focusAdjacentCell(ref.current, 'prev');
  };

  const handleDown = () => {
    if (onMoveDown) onMoveDown();
    else focusAdjacentCell(ref.current, 'next');
  };

  const handleReset = () => {
    onReset?.();
    setStatus('Reset');
  };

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
        <Tooltip>
          <TooltipTrigger
            render={
              <button
                type="button"
                aria-label={onMoveUp ? 'Move cell up' : 'Previous cell'}
                className={action}
                onClick={handleUp}
              />
            }
          >
            <ArrowUp aria-hidden="true" />
          </TooltipTrigger>
          <TooltipContent>{onMoveUp ? 'Move cell up' : 'Previous cell'}</TooltipContent>
        </Tooltip>
        <Tooltip>
          <TooltipTrigger
            render={
              <button
                type="button"
                aria-label={onMoveDown ? 'Move cell down' : 'Next cell'}
                className={action}
                onClick={handleDown}
              />
            }
          >
            <ArrowDown aria-hidden="true" />
          </TooltipTrigger>
          <TooltipContent>{onMoveDown ? 'Move cell down' : 'Next cell'}</TooltipContent>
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
              render={<button type="button" aria-label="Edit cell" className={action} onClick={onEdit} />}
            >
              <Pencil aria-hidden="true" />
            </TooltipTrigger>
            <TooltipContent>Edit cell</TooltipContent>
          </Tooltip>
        )}
        {onDelete ? (
          <Tooltip>
            <TooltipTrigger
              render={
                <button
                  type="button"
                  aria-label="Delete cell"
                  className={cn(action, 'hover:text-destructive')}
                  onClick={onDelete}
                />
              }
            >
              <Trash2 aria-hidden="true" />
            </TooltipTrigger>
            <TooltipContent>Delete cell</TooltipContent>
          </Tooltip>
        ) : onReset ? (
          <Tooltip>
            <TooltipTrigger
              render={<button type="button" aria-label="Reset cell" className={action} onClick={handleReset} />}
            >
              <RotateCcw aria-hidden="true" />
            </TooltipTrigger>
            <TooltipContent>Reset cell</TooltipContent>
          </Tooltip>
        ) : null}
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
            {(onReset || onDelete) && <DropdownMenuSeparator />}
            {onReset && <DropdownMenuItem onClick={handleReset}>Reset cell</DropdownMenuItem>}
            {onDelete && (
              <DropdownMenuItem variant="destructive" onClick={onDelete}>
                Delete cell
              </DropdownMenuItem>
            )}
          </DropdownMenuContent>
        </DropdownMenu>
      </m.div>
    </MotionProvider>
  );
}
