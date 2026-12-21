import { Menu } from '@litetok/notebook-react/notebook';
import { MotionProvider, snappySpring } from '@litetok/ui/lib/motion';
import * as m from 'motion/react-m';
import { useEffect, useId, useRef, useState } from 'react';

export type NotebookSection = { id: string; label: string };

const MotionMenu = m.create(Menu);

function useActiveSection(sections: readonly NotebookSection[]) {
  const menuRef = useRef<HTMLElement>(null);
  const [activeId, setActiveId] = useState<string>();

  useEffect(() => {
    const canvas = menuRef.current?.closest('[data-slot="notebook"]')?.querySelector('[data-slot="notebook-canvas"]');
    if (!canvas) return;
    const cells = sections.map(({ id }) => document.getElementById(id));

    const update = () => {
      // Include the scroll margin above a cell reached by a fragment link.
      const top = canvas.getBoundingClientRect().top + 48;
      const current = cells.findLast((cell) => cell && cell.getBoundingClientRect().top <= top);
      setActiveId(current?.id ?? sections[0]?.id);
    };

    // Hydration can happen after pageshow. Respect any position the browser restored.
    const restoreFragment = () => {
      if (canvas.scrollTop || !location.hash) return;
      const target = cells.find((cell) => cell && `#${encodeURIComponent(cell.id)}` === location.hash);
      (target ?? canvas.querySelector(':target'))?.scrollIntoView();
    };
    if (document.readyState === 'complete') restoreFragment();
    else window.addEventListener('pageshow', restoreFragment, { once: true });

    canvas.addEventListener('scroll', update);
    const observer = new ResizeObserver(update);
    const content = canvas.querySelector('[data-slot="notebook-content"]');
    if (content) observer.observe(content);
    update();
    return () => {
      canvas.removeEventListener('scroll', update);
      window.removeEventListener('pageshow', restoreFragment);
      observer.disconnect();
    };
  }, [sections]);

  return { menuRef, activeId };
}

function revealActiveLink(link: HTMLAnchorElement | null) {
  const menu = link?.parentElement;
  if (menu && menu.scrollWidth > menu.clientWidth) {
    link.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  }
}

export function SectionMenu({ sections }: { sections: readonly NotebookSection[] }) {
  const { menuRef, activeId } = useActiveSection(sections);
  const indicatorId = useId();

  return (
    <MotionProvider>
      <MotionMenu ref={menuRef} layoutScroll aria-label="Notebook sections">
        {sections.map(({ id, label }) => {
          const active = id === activeId;
          return (
            <a
              key={id}
              href={`#${encodeURIComponent(id)}`}
              aria-current={active ? 'location' : undefined}
              ref={active ? revealActiveLink : undefined}
            >
              {active && (
                <m.span
                  layoutId={indicatorId}
                  transition={snappySpring}
                  aria-hidden="true"
                  className="pointer-events-none absolute inset-0 rounded-full bg-primary/15"
                />
              )}
              <span className="relative">{label}</span>
            </a>
          );
        })}
      </MotionMenu>
    </MotionProvider>
  );
}
