import type { Kernel, Output } from '@litetok/notebook-core';
import { Badge } from '@litetok/ui/components/badge';
import { Button } from '@litetok/ui/components/button';
import { Input } from '@litetok/ui/components/input';
import { cn } from '@litetok/ui/lib/utils';
import { ChevronDown, ChevronUp, CornerDownLeft, Search, Trash2 } from 'lucide-react';
import { useEffect, useMemo, useRef, useState, type ComponentProps, type FormEvent, type KeyboardEvent } from 'react';
import { clearLogs, notebookSignal, recordExecution, scrollToCell, useNotebookWorkbench } from '../workbench.ts';

export type TocEntry = {
  readonly id: string;
  readonly label: string;
  readonly level: 1 | 2 | 3;
};

function scanHeadings(): readonly TocEntry[] {
  if (typeof document === 'undefined') return [];
  const canvas = document.querySelector('[data-slot="notebook-canvas"]');
  if (!canvas) return [];
  const entries: TocEntry[] = [];
  for (const heading of canvas.querySelectorAll<HTMLElement>('h1, h2, h3')) {
    const cell = heading.closest<HTMLElement>('[data-slot="cell"]');
    const id = cell?.id || heading.id;
    const label = heading.textContent?.trim().replace(/\.$/, '') ?? '';
    if (!id || !label) continue;
    const level = heading.tagName === 'H1' ? 1 : heading.tagName === 'H2' ? 2 : 3;
    entries.push({ id, label, level });
  }
  return entries;
}

export type TableOfContentsProps = Omit<ComponentProps<'nav'>, 'children'> & {
  items?: readonly TocEntry[];
  onSelect?: (id: string) => void;
};

export function TableOfContents({ items, onSelect, className, ...props }: TableOfContentsProps) {
  const [scanned, setScanned] = useState<readonly TocEntry[]>([]);
  const [activeId, setActiveId] = useState<string | null>(null);
  const entries = items ?? scanned;

  useEffect(() => {
    if (items) return;
    setScanned(scanHeadings());
  }, [items]);

  useEffect(() => {
    const canvas = document.querySelector<HTMLElement>('[data-slot="notebook-canvas"]');
    if (!canvas || entries.length === 0) return;

    const update = () => {
      const top = canvas.getBoundingClientRect().top + 64;
      let current = entries[0]?.id ?? null;
      for (const entry of entries) {
        const el = document.getElementById(entry.id);
        if (el && el.getBoundingClientRect().top <= top) current = entry.id;
      }
      setActiveId(current);
    };

    update();
    canvas.addEventListener('scroll', update, { passive: true });
    return () => canvas.removeEventListener('scroll', update);
  }, [entries]);

  return (
    <nav
      aria-label="Table of contents"
      data-slot="notebook-toc"
      className={cn('flex flex-col gap-0.5', className)}
      {...props}
    >
      {entries.map((entry) => {
        const isActive = activeId === entry.id;
        return (
          <button
            key={entry.id}
            type="button"
            aria-current={isActive ? 'location' : undefined}
            data-state={isActive ? 'active' : 'inactive'}
            onClick={() => {
              scrollToCell(entry.id);
              onSelect?.(entry.id);
            }}
            className={cn(
              'flex w-full cursor-pointer items-center rounded-lg px-2.5 py-1.5 text-left text-xs transition-colors',
              entry.level === 1 && 'font-semibold text-foreground',
              entry.level === 2 && 'pl-4 text-muted-foreground',
              entry.level === 3 && 'pl-6 text-muted-foreground',
              'hover:bg-muted hover:text-foreground',
              'data-[state=active]:bg-primary/10 data-[state=active]:font-medium data-[state=active]:text-primary',
            )}
          >
            <span className="truncate">{entry.label}</span>
          </button>
        );
      })}
    </nav>
  );
}

type SearchMatch = {
  readonly cellId: string;
  readonly heading: string;
  readonly snippet: string;
};

function searchNotebookCells(query: string): readonly SearchMatch[] {
  const trimmed = query.trim().toLowerCase();
  if (!trimmed || typeof document === 'undefined') return [];
  const canvas = document.querySelector('[data-slot="notebook-canvas"]');
  if (!canvas) return [];
  const matches: SearchMatch[] = [];
  for (const cell of canvas.querySelectorAll<HTMLElement>('[data-slot="cell"]')) {
    const id = cell.id;
    if (!id) continue;
    const text = (cell.textContent ?? '').replace(/\s+/g, ' ').trim();
    const index = text.toLowerCase().indexOf(trimmed);
    if (index < 0) continue;
    const start = Math.max(0, index - 32);
    const end = Math.min(text.length, index + trimmed.length + 56);
    const prefix = start > 0 ? '…' : '';
    const suffix = end < text.length ? '…' : '';
    const heading = cell.querySelector('h1, h2, h3')?.textContent?.trim() || id;
    matches.push({
      cellId: id,
      heading,
      snippet: `${prefix}${text.slice(start, end)}${suffix}`,
    });
  }
  return matches;
}

export type FindInNotebookProps = Omit<ComponentProps<'div'>, 'children'> & {
  onSelect?: (cellId: string) => void;
};

export function FindInNotebook({ onSelect, className, ...props }: FindInNotebookProps) {
  const [query, setQuery] = useState('');
  const [index, setIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    inputRef.current?.focus();
  }, []);

  const matches = useMemo(() => searchNotebookCells(query), [query]);
  const currentIndex = matches.length === 0 ? -1 : index % matches.length;

  const jumpTo = (targetIndex: number) => {
    if (matches.length === 0) return;
    const normalized = (targetIndex + matches.length) % matches.length;
    setIndex(normalized);
    const match = matches[normalized];
    if (match) {
      scrollToCell(match.cellId, { focus: false });
      onSelect?.(match.cellId);
    }
  };

  const handleKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === 'Enter' && matches.length > 0) {
      event.preventDefault();
      jumpTo(event.shiftKey ? currentIndex - 1 : currentIndex + 1);
    }
  };

  return (
    <div data-slot="notebook-find" className={cn('flex flex-col gap-3', className)} {...props}>
      <div className="flex items-center gap-1.5">
        <div className="relative flex-1">
          <Search
            aria-hidden="true"
            className="pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2 text-muted-foreground"
          />
          <Input
            ref={inputRef}
            type="search"
            value={query}
            onChange={(event) => {
              setQuery(event.target.value);
              setIndex(0);
            }}
            onKeyDown={handleKeyDown}
            placeholder="Find in notebook..."
            aria-label="Find in notebook"
            className="h-8 pl-8 text-xs"
          />
        </div>
        <Button
          size="icon-sm"
          variant="ghost"
          aria-label="Previous match"
          disabled={matches.length === 0}
          onClick={() => jumpTo(currentIndex - 1)}
        >
          <ChevronUp aria-hidden="true" />
        </Button>
        <Button
          size="icon-sm"
          variant="ghost"
          aria-label="Next match"
          disabled={matches.length === 0}
          onClick={() => jumpTo(currentIndex + 1)}
        >
          <ChevronDown aria-hidden="true" />
        </Button>
      </div>

      <div aria-live="polite" className="text-xs text-muted-foreground">
        {query.trim() === ''
          ? 'Search headings, prose, and code cells.'
          : matches.length === 0
            ? 'No matches found.'
            : `${currentIndex + 1} of ${matches.length} matching cells`}
      </div>

      {matches.length > 0 && (
        <div className="flex flex-col gap-1">
          {matches.map((match, matchIndex) => (
            <button
              key={match.cellId}
              type="button"
              data-state={matchIndex === currentIndex ? 'active' : 'inactive'}
              onClick={() => jumpTo(matchIndex)}
              className={cn(
                'flex flex-col gap-0.5 rounded-lg border border-transparent px-2.5 py-2 text-left transition-colors',
                'hover:bg-muted data-[state=active]:border-border data-[state=active]:bg-muted',
              )}
            >
              <span className="truncate font-mono text-[11px] font-medium text-foreground">{match.heading}</span>
              <span className="line-clamp-2 text-xs text-muted-foreground">{match.snippet}</span>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

export type KernelModuleInfo = {
  readonly name: string;
  readonly exports: readonly string[];
  readonly description?: string;
};

function summarizeOutputs(outputs: readonly Output[]): string {
  const first = outputs[0];
  if (!first) return 'no output';
  if (first.kind === 'error') return `error: ${first.text}`;
  if (first.kind === 'display') return `${outputs.length} display (${first.display.type})`;
  return first.text.slice(0, 80);
}

export type VariablesViewProps = Omit<ComponentProps<'div'>, 'children'> & {
  modules: readonly KernelModuleInfo[];
};

export function VariablesView({ modules, className, ...props }: VariablesViewProps) {
  const { state } = useNotebookWorkbench();

  return (
    <div data-slot="notebook-variables" className={cn('grid gap-4 md:grid-cols-2', className)} {...props}>
      <div className="flex flex-col gap-1.5">
        <div className="text-[11px] font-semibold tracking-wide text-muted-foreground uppercase">
          Available kernel modules
        </div>
        <div className="flex flex-col gap-1">
          {modules.map((mod) => (
            <div
              key={mod.name}
              className="flex flex-wrap items-baseline gap-x-2 gap-y-0.5 rounded-md bg-muted/50 px-2.5 py-1.5"
            >
              <code className="font-mono text-xs font-medium text-primary">{mod.name}</code>
              <span className="font-mono text-[11px] text-muted-foreground">{mod.exports.join(', ')}</span>
            </div>
          ))}
        </div>
      </div>

      <div className="flex flex-col gap-1.5">
        <div className="text-[11px] font-semibold tracking-wide text-muted-foreground uppercase">
          Recent cell runs ({state.executions.length})
        </div>
        {state.executions.length === 0 ? (
          <p className="text-xs text-muted-foreground">
            Run any code cell or click Run all to inspect live timings and outputs.
          </p>
        ) : (
          <div className="flex flex-col gap-1">
            {state.executions.slice(0, 12).map((entry) => {
              const canJump = typeof document !== 'undefined' && document.getElementById(entry.cellId) !== null;
              const content = (
                <>
                  <span className="min-w-0 truncate font-mono text-xs font-medium text-foreground">{entry.cellId}</span>
                  <span className="min-w-0 flex-1 truncate font-mono text-[11px] text-muted-foreground">
                    {summarizeOutputs(entry.outputs)}
                  </span>
                  <Badge variant="secondary" className="shrink-0 font-mono text-[10px]">
                    {entry.durationMs.toFixed(1)} ms
                  </Badge>
                </>
              );
              return canJump ? (
                <button
                  key={entry.cellId}
                  type="button"
                  onClick={() => scrollToCell(entry.cellId)}
                  className="flex cursor-pointer items-center justify-between gap-2 rounded-md bg-muted/50 px-2.5 py-1.5 text-left hover:bg-muted"
                >
                  {content}
                </button>
              ) : (
                <div
                  key={entry.cellId}
                  className="flex items-center justify-between gap-2 rounded-md bg-muted/50 px-2.5 py-1.5 text-left"
                >
                  {content}
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
}

export type TerminalReplProps = Omit<ComponentProps<'div'>, 'children'> & {
  loadKernel: () => Promise<Kernel>;
  placeholder?: string;
  preamble?: string;
};

export function TerminalRepl({
  loadKernel,
  placeholder = 'Evaluate a JavaScript expression...',
  preamble = '',
  className,
  ...props
}: TerminalReplProps) {
  const { state } = useNotebookWorkbench();
  const [command, setCommand] = useState('');
  const [history, setHistory] = useState<readonly string[]>([]);
  const [historyIndex, setHistoryIndex] = useState(-1);
  const [running, setRunning] = useState(false);
  const endRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    endRef.current?.scrollIntoView({ block: 'nearest' });
  }, [state.logs.length]);

  const handleSubmit = async (event: FormEvent) => {
    event.preventDefault();
    const trimmed = command.trim();
    if (!trimmed || running) return;
    setRunning(true);
    setHistory((prev) => [trimmed, ...prev.slice(0, 49)]);
    setHistoryIndex(-1);
    setCommand('');
    const source = preamble && !/^\s*import\b/m.test(trimmed) ? `${preamble}\n${trimmed}` : trimmed;
    const startedAt = performance.now();
    const signal = notebookSignal();
    try {
      const kernel = await loadKernel();
      const outputs = await kernel(source);
      if (signal.aborted) return;
      recordExecution({
        cellId: 'terminal',
        source: trimmed,
        outputs: outputs.length > 0 ? outputs : [{ kind: 'result', text: 'undefined' }],
        durationMs: performance.now() - startedAt,
        timestamp: Date.now(),
      });
    } catch (error) {
      if (signal.aborted) return;
      recordExecution({
        cellId: 'terminal',
        source: trimmed,
        outputs: [{ kind: 'error', text: String(error) }],
        durationMs: performance.now() - startedAt,
        timestamp: Date.now(),
      });
    } finally {
      setRunning(false);
    }
  };

  const handleKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === 'ArrowUp' && history.length > 0) {
      event.preventDefault();
      const next = Math.min(historyIndex + 1, history.length - 1);
      setHistoryIndex(next);
      setCommand(history[next] ?? '');
    } else if (event.key === 'ArrowDown') {
      event.preventDefault();
      const next = historyIndex - 1;
      if (next < 0) {
        setHistoryIndex(-1);
        setCommand('');
      } else {
        setHistoryIndex(next);
        setCommand(history[next] ?? '');
      }
    }
  };

  return (
    <div
      data-slot="notebook-terminal"
      className={cn('flex h-full flex-col gap-2 font-mono text-xs', className)}
      {...props}
    >
      <div className="min-h-16 flex-1 space-y-1 overflow-y-auto">
        {state.logs.length === 0 ? (
          <p className="text-muted-foreground">
            Run a JavaScript expression below or execute any notebook cell to view output here.
          </p>
        ) : (
          state.logs.map((entry) => (
            <div key={entry.id} className="flex items-start gap-2">
              <span className="shrink-0 text-muted-foreground">[{entry.cellId}]</span>
              <span
                className={cn(
                  'min-w-0 break-all whitespace-pre-wrap',
                  entry.kind === 'error' ? 'text-destructive' : 'text-foreground',
                )}
              >
                {entry.text}
              </span>
            </div>
          ))
        )}
        <div ref={endRef} />
      </div>

      <form onSubmit={handleSubmit} className="flex items-center gap-1.5 border-t border-border pt-2">
        <span aria-hidden="true" className="text-primary">
          &gt;
        </span>
        <input
          type="text"
          value={command}
          onChange={(event) => setCommand(event.target.value)}
          onKeyDown={handleKeyDown}
          placeholder={placeholder}
          aria-label="Evaluate JavaScript expression"
          disabled={running}
          className="min-w-0 flex-1 bg-transparent text-xs text-foreground outline-none placeholder:text-muted-foreground"
        />
        <Button size="xs" variant="secondary" type="submit" disabled={running || !command.trim()}>
          <CornerDownLeft aria-hidden="true" />
          Run
        </Button>
        {state.logs.length > 0 && (
          <Button size="icon-xs" variant="ghost" aria-label="Clear console" onClick={clearLogs}>
            <Trash2 aria-hidden="true" />
          </Button>
        )}
      </form>
    </div>
  );
}
