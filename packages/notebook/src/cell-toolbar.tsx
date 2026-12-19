import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from '@litetok/ui/components/dropdown-menu';
import { Tooltip, TooltipContent, TooltipTrigger } from '@litetok/ui/components/tooltip';
import { cn } from '@litetok/ui/lib/utils';
import { ArrowDown, ArrowUp, EllipsisVertical, Link, Pencil, Trash2 } from 'lucide-react';
import { useRef, useState, type ComponentProps } from 'react';
import { useCopyToClipboard, useTimeout } from 'usehooks-ts';

export type CellToolbarProps = Omit<ComponentProps<'div'>, 'children'> & {
  copyText?: string;
};

const slot = 'grid size-6 place-items-center rounded';
const action = cn(slot, 'cursor-pointer hover:bg-card hover:text-foreground data-popup-open:bg-card data-popup-open:text-foreground');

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
    <div
      ref={ref}
      data-slot="cell-toolbar"
      className={cn(
        'absolute -top-3.5 right-3 z-10 hidden items-center gap-1 rounded-md border border-border bg-muted px-1.5 py-0.5 text-muted-foreground shadow-md [&_svg]:size-4',
        'group-hover/cell:flex group-focus-within/cell:flex has-data-popup-open:flex',
        className,
      )}
      {...props}
    >
      {status && <span role="status" className="px-1 font-mono text-xs text-foreground">{status}</span>}
      <span aria-hidden="true" className={slot}><ArrowUp /></span>
      <span aria-hidden="true" className={slot}><ArrowDown /></span>
      <Tooltip>
        <TooltipTrigger render={<button type="button" aria-label="Copy link to cell" className={action} onClick={copyLink} />}>
          <Link />
        </TooltipTrigger>
        <TooltipContent>Copy link to cell</TooltipContent>
      </Tooltip>
      <span aria-hidden="true" className={slot}><Pencil /></span>
      <span aria-hidden="true" className={slot}><Trash2 /></span>
      <DropdownMenu>
        <Tooltip>
          <TooltipTrigger render={<DropdownMenuTrigger render={<button type="button" aria-label="More cell actions" className={action} />} />}>
            <EllipsisVertical />
          </TooltipTrigger>
          <TooltipContent>More cell actions</TooltipContent>
        </Tooltip>
        <DropdownMenuContent align="end" className="min-w-44">
          <DropdownMenuItem onClick={copyLink}>Copy link to cell</DropdownMenuItem>
          <DropdownMenuItem onClick={copyCell}>Copy cell</DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
    </div>
  );
}
