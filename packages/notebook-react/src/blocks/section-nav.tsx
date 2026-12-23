import * as ScrollNav from '@stopdividingbyfour/ui/components/scroll-nav';
import { cn, mergeRefs } from '@stopdividingbyfour/ui/lib/utils';
import { useEffect, useRef, type MouseEvent as ReactMouseEvent, type RefObject } from 'react';
import { frameRadius, type NotebookSection } from './notebook';

export const findCanvas = (menu: HTMLElement | null) =>
  menu?.closest('[data-slot="notebook"]')?.querySelector<HTMLElement>('[data-slot="notebook-canvas"]') ?? null;

/** Route nested contents clicks through the same scroll spy as the header links. */
function useContentsClicks(
  contentsRef: RefObject<HTMLElement | null> | undefined,
  scrollTo: (id: string, activeId: string) => void,
) {
  useEffect(() => {
    const contents = contentsRef?.current;
    if (!contents) return;
    const onClick = (event: MouseEvent) => {
      if (!(event.target instanceof Element)) return;
      const link = event.target.closest('a');
      const section = link?.closest<HTMLElement>('[data-toc-group]')?.dataset.tocGroup;
      if (!link?.hash || !section || !ScrollNav.followHash(event, link.hash)) return;
      scrollTo(decodeURIComponent(link.hash.slice(1)), section);
    };
    contents.addEventListener('click', onClick);
    return () => contents.removeEventListener('click', onClick);
  }, [contentsRef, scrollTo]);
}

export function SectionLink({ className, ...props }: ScrollNav.LinkProps) {
  return <ScrollNav.Link className={cn('px-2.5 py-1 sm:px-3 sm:py-1.5', className)} {...props} />;
}

/** Preserve native fragment focus for keyboard jumps while the scroll spy handles scrolling. */
function focusHeading(event: ReactMouseEvent<HTMLAnchorElement>, id: string) {
  if (event.detail !== 0 || !ScrollNav.isPlainClick(event)) return;
  const heading = document.getElementById(id);
  if (!heading) return;
  if (!heading.hasAttribute('tabindex')) heading.tabIndex = -1;
  heading.focus({ preventScroll: true });
}

export type SectionNavProps = Omit<ScrollNav.RootProps, 'value' | 'defaultValue' | 'onValueChange'> & {
  sections: readonly NotebookSection[];
  contentsRef?: RefObject<HTMLElement | null>;
};

/** A canvas section bar. Supply children to compose the links with custom wrappers or indicators. */
export function SectionNav({ sections, contentsRef, children, className, ref, ...props }: SectionNavProps) {
  const navRef = useRef<HTMLElement>(null);
  const spy = ScrollNav.useScrollSpy({
    ids: sections.map(({ id }) => id),
    getContainer: () => findCanvas(navRef.current),
    getContent: (canvas) => canvas.querySelector('[data-slot="notebook-content"]'),
  });
  useContentsClicks(contentsRef, spy.onValueChange);

  return (
    <ScrollNav.ControlledRoot
      ref={mergeRefs(navRef, ref)}
      data-slot="notebook-menu"
      aria-label="On this page"
      className={cn(frameRadius, 'text-[13px]/4 sm:text-sm', className)}
      {...spy}
      {...props}
    >
      {children ??
        sections.map(({ id, label }) => (
          <SectionLink key={id} value={id} onClick={(event) => focusHeading(event, id)}>
            {label}
          </SectionLink>
        ))}
    </ScrollNav.ControlledRoot>
  );
}
