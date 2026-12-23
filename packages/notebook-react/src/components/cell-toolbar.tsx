import { buttonVariants } from '@stopdividingbyfour/ui/components/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@stopdividingbyfour/ui/components/dropdown-menu';
import { Toolbar as ToolbarRoot, ToolbarButton as ToolbarItem } from '@stopdividingbyfour/ui/components/toolbar';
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
  type LucideIcon,
} from 'lucide-react';
import { AnimatePresence } from 'motion/react';
import * as m from 'motion/react-m';
import { useRef, useState, type ComponentProps } from 'react';
import { useCopyToClipboard, useTimeout } from 'usehooks-ts';
import { MotionProvider, quickFade, useHydrated } from '@stopdividingbyfour/ui/lib/motion';
import { focusCell, notebookCells } from './cell-dom';

export type CellToolbarProps = Omit<ComponentProps<typeof ToolbarRoot>, 'children' | 'className'> & {
  className?: string;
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

type ToolbarButtonProps = Omit<ComponentProps<typeof ToolbarItem>, 'className'> & {
  className?: string;
  label: string;
  tooltip?: string;
  icon: LucideIcon;
};

function ToolbarButton({ label, tooltip = label, icon: Icon, className, ...buttonProps }: ToolbarButtonProps) {
  return (
    <Tooltip>
      <TooltipTrigger render={<ToolbarItem aria-label={label} className={cn(action, className)} {...buttonProps} />}>
        <Icon aria-hidden="true" />
      </TooltipTrigger>
      <TooltipContent>{tooltip}</TooltipContent>
    </Tooltip>
  );
}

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
  const hydrated = useHydrated();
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
    const cells = notebookCells(current);
    const target = cells[cells.indexOf(current) + offset];
    if (target) focusCell(target);
  };

  const handleReset = () => {
    onReset?.();
    setStatus('Reset');
  };

  return (
    <MotionProvider>
      <TooltipProvider delay={200}>
        <ToolbarRoot
          ref={mergeRefs(toolbarRef, ref)}
          aria-label="Cell actions"
          data-slot="cell-toolbar"
          className={cn(
            'absolute -top-4 right-3 z-10 flex items-center gap-1 rounded-lg bg-popover px-1.5 py-1 text-muted-foreground shadow-sm ring-1 ring-border [&_svg]:size-4',
            'group-has-data-[slot=cell-header]/cell:-top-7',
            // Keep the toolbar in the tab order even in cells with no other focusable content.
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
          <ToolbarButton
            label="Previous cell"
            icon={ArrowUp}
            onClick={() => focusAdjacentCell(-1)}
            // The toolbar sets its tab stop on the client. Until then, Tab must still reach offscreen cells.
            {...(!hydrated && { tabIndex: 0 })}
          />
          <ToolbarButton label="Next cell" icon={ArrowDown} onClick={() => focusAdjacentCell(1)} />
          <ToolbarButton label="Copy link to cell" icon={Link} onClick={copyLink} />
          {onToggleCode && (
            <ToolbarButton
              label={codeCollapsed ? 'Show code' : 'Hide code'}
              icon={codeCollapsed ? ChevronsUpDown : ChevronsDownUp}
              aria-expanded={!codeCollapsed}
              onClick={onToggleCode}
            />
          )}
          {onEdit && (
            <ToolbarButton
              label="Edit cell"
              tooltip={editing ? 'Editing cell' : undefined}
              icon={Pencil}
              data-state={editing ? 'active' : 'inactive'}
              className="data-[state=active]:bg-primary/15 data-[state=active]:text-primary data-[state=active]:hover:bg-primary/20 data-[state=active]:hover:text-primary dark:data-[state=active]:hover:bg-primary/20"
              onClick={onEdit}
            />
          )}
          {onReset && (
            <ToolbarButton
              label="Reset cell"
              tooltip={modified ? 'Reset modified cell' : undefined}
              icon={RotateCcw}
              className={modified ? 'text-primary hover:text-primary' : undefined}
              onClick={handleReset}
            />
          )}
          <DropdownMenu>
            <Tooltip>
              <TooltipTrigger
                render={
                  <DropdownMenuTrigger render={<ToolbarItem aria-label="More cell actions" className={action} />} />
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
        </ToolbarRoot>
      </TooltipProvider>
    </MotionProvider>
  );
}
