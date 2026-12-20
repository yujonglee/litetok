import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@litetok/ui/components/dialog';
import { Kbd } from '@litetok/ui/components/kbd';
import { cn } from '@litetok/ui/lib/utils';
import {
  defineHotkey,
  useFormatForDisplay,
  useHotkey,
  useHotkeyHint,
  useHotkeys,
  type RegisterableHotkey,
  type UseHotkeyDefinition,
} from '@tanstack/react-hotkeys';
import { useEffect, useMemo, useRef, useState } from 'react';
import { useNotebookWorkbench } from '../workbench.ts';

export type NotebookSection = { id: string; label: string };

export type NotebookHotkeysProps = {
  /** Ordered notebook sections shown in the header navigation. */
  sections?: readonly NotebookSection[];
};

const SECTION_DIGITS = ['1', '2', '3', '4', '5', '6', '7', '8', '9'] as const;

type SectionDigit = (typeof SECTION_DIGITS)[number];

type ShortcutEntry = {
  keys: readonly RegisterableHotkey[];
  label: string;
  note?: string;
};

type ShortcutGroup = {
  title: string;
  items: readonly ShortcutEntry[];
};

const SHORTCUT_GROUPS: readonly ShortcutGroup[] = [
  {
    title: 'Execution',
    items: [
      { keys: ['Mod+Enter'], label: 'Run focused cell' },
      { keys: ['Shift+Enter'], label: 'Run cell and select next' },
      { keys: ['Mod+F9'], label: 'Run all cells' },
    ],
  },
  {
    title: 'Cell navigation',
    items: [
      { keys: ['ArrowUp', 'K'], label: 'Select previous cell' },
      { keys: ['ArrowDown', 'J'], label: 'Select next cell' },
      { keys: ['Enter'], label: 'Focus code editor' },
      { keys: ['Escape'], label: 'Exit editor to cell focus' },
    ],
  },
  {
    title: 'Sections & help',
    items: [
      { keys: ['Mod+1', 'Alt+1'], label: 'Jump to section #1–#9', note: 'Hold Mod or Alt to preview #1–#9' },
      { keys: [['Mod+M', 'H'], '?'], label: 'Toggle keyboard shortcuts' },
    ],
  },
];

function getNotebookRoot(): HTMLElement | null {
  return document.querySelector<HTMLElement>('[data-slot="notebook"]');
}

function getCells(): HTMLElement[] {
  const root = getNotebookRoot() ?? document;
  return Array.from(root.querySelectorAll<HTMLElement>('[data-slot="cell"]'));
}

function getActiveCell(): HTMLElement | null {
  const active = document.activeElement;
  if (active instanceof HTMLElement) {
    const cell = active.closest<HTMLElement>('[data-slot="cell"]');
    if (cell) return cell;
  }
  return null;
}

function focusCell(cell: HTMLElement | undefined) {
  if (!cell) return;
  cell.focus({ preventScroll: true });
  cell.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
}

function isVisibleElement(element: HTMLElement): boolean {
  if (element.closest('[hidden]')) return false;
  return element.checkVisibility ? element.checkVisibility() : element.offsetParent !== null;
}

function clickRunButton(button: HTMLButtonElement) {
  if (!button.disabled) button.click();
}

function runCell(cell: HTMLElement | null): boolean {
  if (!cell) return false;
  const button = Array.from(cell.querySelectorAll<HTMLButtonElement>('[data-slot="cell-run-button"]')).find(
    isVisibleElement,
  );
  if (!button) return false;
  clickRunButton(button);
  return true;
}

function runAllCells() {
  const root = getNotebookRoot() ?? document;
  const buttons = Array.from(root.querySelectorAll<HTMLButtonElement>('[data-slot="cell-run-button"]')).filter(
    isVisibleElement,
  );
  for (const button of buttons) {
    clickRunButton(button);
  }
}

function jumpToSection(id: string) {
  const target = document.getElementById(id);
  if (!target) return;
  const hash = `#${encodeURIComponent(id)}`;
  if (location.hash !== hash) {
    // Let client routers own the history entry just as they do for menu clicks.
    const link = document.querySelector<HTMLAnchorElement>(`[data-section-menu] a[href="${hash}"]`);
    if (link) link.click();
    else history.pushState(null, '', hash);
  }
  target.scrollIntoView({ behavior: 'smooth', block: 'start' });
  const cell = target.closest<HTMLElement>('[data-slot="cell"]');
  cell?.focus({ preventScroll: true });
}

function focusCellEditor(cell: HTMLElement): boolean {
  const cmContent = Array.from(cell.querySelectorAll<HTMLElement>('.cm-content')).find(isVisibleElement);
  if (cmContent) {
    cmContent.focus();
    return true;
  }
  const editorPre =
    Array.from(cell.querySelectorAll<HTMLElement>('[data-slot="code-editor"] pre')).find(isVisibleElement) ??
    Array.from(cell.querySelectorAll<HTMLElement>('[data-slot="code-editor"]')).find(isVisibleElement);
  if (editorPre) {
    editorPre.focus();
    return true;
  }
  const toggle = Array.from(cell.querySelectorAll<HTMLButtonElement>('[data-slot="cell-code-toggle"]')).find(
    isVisibleElement,
  );
  if (toggle) {
    toggle.click();
    return true;
  }
  return false;
}

function isInsideEditor(element: Element | null): boolean {
  return Boolean(element?.closest('.cm-editor, [data-slot="code-editor"]'));
}

function isInsideOverlay(element: Element | null): boolean {
  return Boolean(element?.closest('[role="dialog"], [role="menu"], [role="listbox"]'));
}

function ShortcutsModal({ open, onClose }: { open: boolean; onClose: () => void }) {
  const formatForDisplay = useFormatForDisplay();

  return (
    <Dialog open={open} onOpenChange={(next) => !next && onClose()}>
      <DialogContent
        data-slot="notebook-shortcuts-modal"
        className="gap-0 overflow-hidden rounded-2xl border border-border-strong p-0 shadow-xl ring-0 sm:max-w-lg"
      >
        <div className="border-b border-border px-5 py-3.5 pr-12">
          <DialogTitle className="text-sm font-semibold tracking-tight">Keyboard shortcuts</DialogTitle>
          <DialogDescription className="sr-only">
            Keyboard shortcuts for navigating sections and running notebook cells.
          </DialogDescription>
        </div>

        <div className="flex flex-col gap-5 px-5 py-4">
          {SHORTCUT_GROUPS.map((group) => (
            <section key={group.title} className="flex flex-col gap-2">
              <h3 className="text-xs font-medium tracking-wide text-muted-foreground uppercase">{group.title}</h3>
              <ul className="flex flex-col gap-1.5">
                {group.items.map((item) => (
                  <li key={item.label} className="flex items-center justify-between gap-4 py-1 text-sm">
                    <div className="flex min-w-0 flex-col">
                      <span className="text-foreground">{item.label}</span>
                      {item.note && <span className="text-xs text-muted-foreground">{item.note}</span>}
                    </div>
                    <div className="flex shrink-0 items-center gap-1.5">
                      {item.keys.map((key, index) => (
                        <span key={index} className="flex items-center gap-1.5">
                          {index > 0 && <span className="text-xs text-muted-foreground">or</span>}
                          <Kbd className="h-auto rounded-md border border-border-strong px-2 py-0.5 font-mono text-foreground">
                            {formatForDisplay(key)}
                          </Kbd>
                        </span>
                      ))}
                    </div>
                  </li>
                ))}
              </ul>
            </section>
          ))}
        </div>
      </DialogContent>
    </Dialog>
  );
}

/**
 * Registers Colab-style notebook keyboard shortcuts via `@tanstack/react-hotkeys`,
 * reveals `#1`–`#9` section badges on `[data-section-menu]` while Mod/Alt is held,
 * wires `[data-notebook-action="run-all"]`, and renders the shortcuts cheatsheet modal.
 */
export function NotebookHotkeys({ sections = [] }: NotebookHotkeysProps) {
  const { state } = useNotebookWorkbench();
  const [shortcutsOpen, setShortcutsOpen] = useState(false);
  const lastCellRef = useRef<HTMLElement | null>(null);
  const canHandleHotkeys = () => !shortcutsOpen && !state.commandsOpen && !isInsideOverlay(document.activeElement);

  const sectionBindings = useMemo<UseHotkeyDefinition[]>(
    () =>
      sections.slice(0, SECTION_DIGITS.length).map((section, index) => {
        const digit: SectionDigit = SECTION_DIGITS[index]!;
        return defineHotkey({
          hotkey: { default: `Mod+${digit}`, alternates: [`Alt+${digit}`] },
          callback: () => jumpToSection(section.id),
          options: {
            capture: true,
            ignoreInputs: false,
            preventDefault: true,
            meta: { name: `Jump to ${section.label}` },
          },
        });
      }),
    [sections],
  );

  useHotkeys(sectionBindings);

  const showModHints = useHotkeyHint('Mod+1', { delay: 100 });
  const showAltHints = useHotkeyHint('Alt+1', { delay: 100 });
  const showSectionHints = showModHints || showAltHints;

  useEffect(() => {
    const menus = document.querySelectorAll<HTMLElement>('[data-section-menu]');
    for (const menu of menus) {
      menu.dataset.hotkeyHints = showSectionHints ? 'true' : 'false';
    }
  }, [showSectionHints]);

  useEffect(() => {
    const onFocusIn = (event: FocusEvent) => {
      if (event.target instanceof HTMLElement) {
        const cell = event.target.closest<HTMLElement>('[data-slot="cell"]');
        if (cell) lastCellRef.current = cell;
      }
    };
    const onClick = (event: MouseEvent) => {
      if (!(event.target instanceof Element)) return;
      const runAllTrigger = event.target.closest('[data-notebook-action="run-all"]');
      if (runAllTrigger) {
        runAllCells();
        return;
      }
      const shortcutsTrigger = event.target.closest('[data-notebook-action="shortcuts"]');
      if (shortcutsTrigger) {
        setShortcutsOpen(true);
      }
    };
    document.addEventListener('focusin', onFocusIn);
    document.addEventListener('click', onClick);
    return () => {
      document.removeEventListener('focusin', onFocusIn);
      document.removeEventListener('click', onClick);
    };
  }, []);

  const resolveCell = () => getActiveCell() ?? (lastCellRef.current?.isConnected ? lastCellRef.current : null);

  const moveCell = (delta: -1 | 1) => {
    const cells = getCells();
    if (cells.length === 0) return;
    const current = resolveCell();
    const index = current ? cells.indexOf(current) : -1;
    const nextIndex =
      index === -1 ? (delta > 0 ? 0 : cells.length - 1) : Math.max(0, Math.min(cells.length - 1, index + delta));
    const next = cells[nextIndex];
    if (next) {
      lastCellRef.current = next;
      focusCell(next);
    }
  };

  useHotkey(
    'Mod+Enter',
    () => {
      const cell = resolveCell();
      if (cell) runCell(cell);
    },
    { capture: true, ignoreInputs: false, enabled: canHandleHotkeys, meta: { name: 'Run focused cell' } },
  );

  useHotkey(
    'Shift+Enter',
    () => {
      const cell = resolveCell();
      if (!cell) return;
      runCell(cell);
      const cells = getCells();
      const index = cells.indexOf(cell);
      const next = index >= 0 ? cells[index + 1] : undefined;
      if (next) {
        lastCellRef.current = next;
        focusCell(next);
      }
    },
    {
      capture: true,
      ignoreInputs: false,
      enabled: () => canHandleHotkeys() && Boolean(getActiveCell()),
      meta: { name: 'Run cell and select next' },
    },
  );

  useHotkey(
    'Mod+F9',
    () => {
      runAllCells();
    },
    { capture: true, ignoreInputs: false, enabled: canHandleHotkeys, meta: { name: 'Run all cells' } },
  );

  useHotkey({ default: 'ArrowDown', alternates: ['J'] }, () => moveCell(1), {
    enabled: canHandleHotkeys,
    meta: { name: 'Select next cell' },
  });

  useHotkey({ default: 'ArrowUp', alternates: ['K'] }, () => moveCell(-1), {
    enabled: canHandleHotkeys,
    meta: { name: 'Select previous cell' },
  });

  useHotkey(
    'Enter',
    () => {
      const active = document.activeElement;
      if (active instanceof HTMLElement && active.matches('[data-slot="cell"]')) {
        focusCellEditor(active);
      }
    },
    {
      enabled: () => canHandleHotkeys() && Boolean(document.activeElement?.matches('[data-slot="cell"]')),
      meta: { name: 'Focus code editor' },
    },
  );

  useHotkey(
    'Escape',
    (event) => {
      const active = document.activeElement;
      if (active instanceof HTMLElement && isInsideEditor(active)) {
        event.preventDefault();
        const cell = active.closest<HTMLElement>('[data-slot="cell"]');
        active.blur();
        if (cell) {
          lastCellRef.current = cell;
          cell.focus({ preventScroll: true });
        }
      }
    },
    {
      enabled: canHandleHotkeys,
      preventDefault: false,
      stopPropagation: false,
      ignoreDefaultPrevented: true,
      meta: { name: 'Exit editor to cell focus' },
    },
  );

  useHotkey(['Mod+M', 'H'], () => setShortcutsOpen((open) => !open), {
    enabled: () => !state.commandsOpen,
    meta: { name: 'Toggle keyboard shortcuts' },
  });

  useHotkey('?', () => setShortcutsOpen((open) => !open), {
    enabled: () => !state.commandsOpen,
    meta: { name: 'Toggle keyboard shortcuts' },
  });

  return <ShortcutsModal open={shortcutsOpen} onClose={() => setShortcutsOpen(false)} />;
}

export function SectionHintBadge({ index, className }: { index: number; className?: string }) {
  return (
    <kbd
      data-slot="section-hint"
      aria-hidden="true"
      className={cn(
        'pointer-events-none absolute top-0 right-0.5 inline-flex scale-90 items-center rounded bg-primary px-1 font-mono text-[10px] leading-3.5 font-semibold text-primary-foreground opacity-0 shadow-xs transition-[opacity,transform] duration-150',
        className,
      )}
    >
      #{index}
    </kbd>
  );
}
