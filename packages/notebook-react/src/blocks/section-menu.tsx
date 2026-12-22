import * as ScrollNav from '@stopdividingbyfour/ui/components/scroll-nav';
import { MotionProvider } from '@stopdividingbyfour/ui/lib/motion';
import { cn, mergeRefs } from '@stopdividingbyfour/ui/lib/utils';
import {
  cancelFrame,
  frame,
  mix,
  useMotionValue,
  useMotionValueEvent,
  useReducedMotion,
  useScroll,
  useSpring,
  useTransform,
  type MotionStyle,
  type MotionValue,
} from 'motion/react';
import * as m from 'motion/react-m';
import { useEffect, useLayoutEffect, useRef, type ReactNode, type RefObject } from 'react';
import { frameRadius, type NotebookSection } from './notebook';
import { contentsLink, flightAt, measureDock, openness, type Dock } from './section-dock';

/** Smooths sideways travel when the wheel moves the canvas in large steps. */
const GLIDE = { stiffness: 700, damping: 50, mass: 0.6 };

const useIsomorphicLayoutEffect = typeof window === 'undefined' ? useEffect : useLayoutEffect;

const findCanvas = (menu: HTMLElement | null) =>
  menu?.closest('[data-slot="notebook"]')?.querySelector<HTMLElement>('[data-slot="notebook-canvas"]') ?? null;

type DockMotion = {
  contentsRef: RefObject<HTMLElement | null>;
  dock: MotionValue<Dock | null>;
  /** 0 while the menu row is closed, 1 once it is fully open. */
  open: MotionValue<number>;
  scroll: MotionValue<number>;
};

function useDockMotion(menuRef: RefObject<HTMLElement | null>, navRef: RefObject<HTMLElement | null>): DockMotion {
  const canvasRef = useRef<HTMLElement>(null);
  const contentsRef = useRef<HTMLElement>(null);
  // Runs before `useScroll` reads its container.
  useIsomorphicLayoutEffect(() => {
    canvasRef.current = findCanvas(menuRef.current);
    contentsRef.current = canvasRef.current?.querySelector<HTMLElement>('[data-slot="notebook-contents"]') ?? null;
  }, []);

  const { scrollY: scroll } = useScroll({ container: canvasRef });
  const dock = useMotionValue<Dock | null>(null);
  const open = useMotionValue(0);
  const updateOpen = () => {
    const current = dock.get();
    open.set(current ? openness(current, scroll.get()) : 1);
  };
  useMotionValueEvent(scroll, 'change', updateOpen);
  useMotionValueEvent(dock, 'change', updateOpen);

  useIsomorphicLayoutEffect(() => {
    const menu = menuRef.current;
    const canvas = canvasRef.current;
    if (!menu || !canvas) return;
    const contents = contentsRef.current;
    const measure = () => {
      scroll.set(canvas.scrollTop);
      dock.set(measureDock(menu, canvas, contents));
      updateOpen();
    };
    measure();
    const observer = new ResizeObserver(measure);
    for (const element of [navRef.current, contents, canvas.querySelector('[data-slot="notebook-content"]')]) {
      if (element) observer.observe(element);
    }
    // From here the motion values own the menu, once their first render is on the page.
    const takeOver = () => {
      menu.dataset.live = '';
      delete menu.dataset.docked;
    };
    frame.postRender(takeOver);
    return () => {
      cancelFrame(takeOver);
      observer.disconnect();
    };
  }, []);

  return { contentsRef, dock, open, scroll };
}

/** Routes clicks in the contents through the scroll spy, so the menu tracks the parent section. */
function useContentsClicks(
  contentsRef: RefObject<HTMLElement | null>,
  scrollTo: (id: string, activeId: string) => void,
) {
  useEffect(() => {
    const contents = contentsRef.current;
    if (!contents) return;
    const onClick = (event: MouseEvent) => {
      if (!ScrollNav.isPlainClick(event)) return;
      const link = (event.target as Element).closest('a');
      const section = link?.closest<HTMLElement>('[data-toc-group]')?.dataset.tocGroup;
      if (!link?.hash || !section) return;
      event.preventDefault();
      if (location.hash !== link.hash) history.pushState(null, '', link.hash);
      scrollTo(decodeURIComponent(link.hash.slice(1)), section);
    };
    contents.addEventListener('click', onClick);
    return () => contents.removeEventListener('click', onClick);
  }, [scrollTo]);
}

type SlotProps = { id: string; motion: DockMotion; children: ReactNode };

function Slot({ id, motion: { contentsRef, dock, open, scroll }, children }: SlotProps) {
  const reduced = useReducedMotion();
  const flight = useTransform(() => flightAt(dock.get(), id, scroll.get()));
  const away = useSpring(0, GLIDE);
  const x = useTransform(() => (reduced ? 0 : flight.get().dx * away.get()));
  const y = useTransform(() => (reduced ? 0 : flight.get().y));
  const scale = useTransform(() => (reduced ? 1 : mix(1, flight.get().scale, away.get())));
  // SSR renders the closed state; only the desktop layout reads these variables.
  const visibility = useMotionValue('hidden');
  const pointerEvents = useMotionValue('none');

  const sync = () => {
    // Read directly: `flight` is a frame behind when `dock` changes.
    const target = flightAt(dock.get(), id, scroll.get());
    const docked = reduced ? open.get() === 1 : target.y === 0;
    const visible = reduced ? docked : target.away < 1 || away.get() < 0.999;
    visibility.set(visible ? 'visible' : 'hidden');
    // A link in flight must not take the wheel from the canvas under it.
    pointerEvents.set(docked ? 'auto' : 'none');
    const link = contentsLink(contentsRef.current, id);
    // Opacity keeps the contents link focusable while its copy is in flight.
    if (link) link.style.opacity = visible && !reduced ? '0' : '';
  };
  useMotionValueEvent(flight, 'change', ({ away: target }) => {
    away.set(target);
    sync();
  });
  useMotionValueEvent(away, 'change', sync);
  useMotionValueEvent(open, 'change', sync);
  // A new layout is not movement, so it must not animate.
  const settle = () => {
    away.jump(flightAt(dock.get(), id, scroll.get()).away);
    sync();
  };
  useMotionValueEvent(dock, 'change', settle);
  useEffect(settle);

  return (
    <span data-section-slot={id} className="flex shrink-0">
      <m.span
        className="flex origin-[0.75rem_50%] md:[pointer-events:var(--slot-events)] md:[visibility:var(--slot-visibility)] group-data-docked/dock:[--slot-events:auto]! group-data-docked/dock:[--slot-visibility:visible]!"
        style={{ x, y, scale, '--slot-visibility': visibility, '--slot-events': pointerEvents } as MotionStyle}
      >
        {children}
      </m.span>
    </span>
  );
}

export type SectionMenuProps = Omit<ScrollNav.RootProps, 'value' | 'defaultValue' | 'onValueChange' | 'children'> & {
  sections: readonly NotebookSection[];
};

/**
 * Section links in the notebook header. On desktop, when the canvas holds a
 * `Notebook.Contents`, the menu stays closed until those links scroll up into it.
 * Before hydration, a page script can set `data-docked` to show the open menu.
 */
export function SectionMenu({ sections, className, ref, ...props }: SectionMenuProps) {
  const menuRef = useRef<HTMLDivElement>(null);
  const navRef = useRef<HTMLElement>(null);
  const { onValueChange, value } = ScrollNav.useScrollSpy({
    ids: sections.map(({ id }) => id),
    getContainer: () => findCanvas(menuRef.current),
    getContent: (container) => container.querySelector('[data-slot="notebook-content"]'),
  });
  const motion = useDockMotion(menuRef, navRef);
  useContentsClicks(motion.contentsRef, onValueChange);

  return (
    <MotionProvider>
      <m.div
        ref={menuRef}
        data-slot="notebook-menu-dock"
        className="group/dock relative col-span-full row-start-2 min-w-0 data-docked:[--menu-open:1]! md:pointer-events-none md:h-0"
        style={{ '--menu-open': motion.open } as MotionStyle}
      >
        <div
          aria-hidden="true"
          className={cn(
            frameRadius,
            'absolute inset-x-0 top-2 hidden h-10 bg-muted opacity-(--menu-open) ring-8 ring-background md:block',
          )}
        />
        <div data-slot="notebook-menu-row" className="md:absolute md:inset-x-0 md:top-0 md:h-12 md:pt-2">
          <ScrollNav.Root
            ref={mergeRefs(navRef, ref)}
            data-slot="notebook-menu"
            aria-label="Notebook sections"
            className={cn(
              frameRadius,
              'text-[13px]/4 sm:text-sm md:pointer-events-none md:overflow-visible md:bg-transparent',
              className,
            )}
            value={value}
            onValueChange={onValueChange}
            {...props}
          >
            {sections.map(({ id, label }) => (
              <Slot key={id} id={id} motion={motion}>
                <ScrollNav.Link
                  value={id}
                  className="px-2.5 py-1 sm:px-3 sm:py-1.5 md:data-[state=active]:text-[color-mix(in_oklab,var(--primary)_calc(var(--menu-open)*100%),var(--foreground))]"
                  indicator={
                    <span className="absolute inset-0 md:opacity-[calc(var(--menu-open)*5-4)]">
                      <ScrollNav.Indicator />
                    </span>
                  }
                >
                  {label}
                </ScrollNav.Link>
              </Slot>
            ))}
          </ScrollNav.Root>
        </div>
      </m.div>
    </MotionProvider>
  );
}
