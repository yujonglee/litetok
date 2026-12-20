import type { Kernel } from '@litetok/notebook-core';
import { Button } from '@litetok/ui/components/button';
import { Textarea } from '@litetok/ui/components/textarea';
import { useEffect, useRef, useState } from 'react';
import * as Cell from '../components/cell.tsx';
import type { AnyDisplayRegistry } from '../components/registry.tsx';
import {
  moveScratchpadCell,
  removeScratchpadCell,
  updateScratchpadCell,
  useNotebookWorkbench,
  type ScratchpadTextCell,
} from '../workbench.ts';
import { CodeCell } from './code-cell.tsx';

function ScratchpadNote({
  cell,
  canMoveUp,
  canMoveDown,
}: {
  cell: ScratchpadTextCell;
  canMoveUp: boolean;
  canMoveDown: boolean;
}) {
  const [editing, setEditing] = useState(cell.text.trim().length === 0);
  const textareaRef = useRef<HTMLTextAreaElement>(null);

  useEffect(() => {
    if (editing) textareaRef.current?.focus();
  }, [editing]);

  return (
    <Cell.Root id={cell.id}>
      <Cell.Body variant="frame">
        <Cell.Toolbar
          copyText={cell.text}
          onEdit={() => setEditing(true)}
          onMoveUp={canMoveUp ? () => moveScratchpadCell(cell.id, 'up') : undefined}
          onMoveDown={canMoveDown ? () => moveScratchpadCell(cell.id, 'down') : undefined}
          onDelete={() => removeScratchpadCell(cell.id)}
        />
        {editing ? (
          <div className="flex flex-col gap-2 p-3">
            <label htmlFor={`${cell.id}-input`} className="sr-only">
              Scratchpad note
            </label>
            <Textarea
              id={`${cell.id}-input`}
              ref={textareaRef}
              value={cell.text}
              onChange={(event) => updateScratchpadCell(cell.id, { text: event.target.value })}
              placeholder="Write a scratchpad note..."
              rows={3}
              className="min-h-20 resize-y border-border bg-surface text-sm"
            />
            <div className="flex items-center justify-between gap-2">
              <span className="text-xs text-muted-foreground">Local scratchpad note (not saved to disk)</span>
              <Button size="xs" variant="secondary" onClick={() => setEditing(false)}>
                Done
              </Button>
            </div>
          </div>
        ) : (
          <Cell.Prose onDoubleClick={() => setEditing(true)} className="cursor-text whitespace-pre-wrap">
            {cell.text.trim() ? (
              <p>{cell.text}</p>
            ) : (
              <p className="text-muted-foreground italic">Empty note — click edit to write.</p>
            )}
          </Cell.Prose>
        )}
      </Cell.Body>
    </Cell.Root>
  );
}

export type ScratchpadCellsProps = {
  loadKernel: () => Promise<Kernel>;
  registry?: AnyDisplayRegistry;
};

export function ScratchpadCells({ loadKernel, registry }: ScratchpadCellsProps) {
  const { state } = useNotebookWorkbench();
  const prevCountRef = useRef(0);

  useEffect(() => {
    if (state.cells.length > prevCountRef.current) {
      const newest = state.cells[state.cells.length - 1];
      if (newest) {
        requestAnimationFrame(() => {
          const el = document.getElementById(newest.id);
          el?.scrollIntoView({ behavior: 'smooth', block: 'center' });
        });
      }
    }
    prevCountRef.current = state.cells.length;
  }, [state.cells]);

  if (state.cells.length === 0) return null;

  return (
    <div data-slot="notebook-scratchpad" className="flex flex-col gap-3">
      {state.cells.map((cell, index) => {
        const canMoveUp = index > 0;
        const canMoveDown = index < state.cells.length - 1;
        if (cell.kind === 'text') {
          return <ScratchpadNote key={cell.id} cell={cell} canMoveUp={canMoveUp} canMoveDown={canMoveDown} />;
        }
        return (
          <CodeCell
            key={cell.id}
            id={cell.id}
            cellId={cell.id}
            code={cell.initialCode}
            lang="ts"
            output={[]}
            loadKernel={loadKernel}
            registry={registry}
            onSourceChange={(next) => updateScratchpadCell(cell.id, { code: next })}
            onMoveUp={canMoveUp ? () => moveScratchpadCell(cell.id, 'up') : undefined}
            onMoveDown={canMoveDown ? () => moveScratchpadCell(cell.id, 'down') : undefined}
            onDelete={() => removeScratchpadCell(cell.id)}
          />
        );
      })}
    </div>
  );
}
