import type { Output } from '@litetok/notebook-core';
import { useSyncExternalStore } from 'react';

export type ScratchpadCodeCell = {
  readonly id: string;
  readonly kind: 'code';
  readonly initialCode: string;
  readonly code: string;
  readonly title?: string;
};

export type ScratchpadTextCell = {
  readonly id: string;
  readonly kind: 'text';
  readonly text: string;
};

export type ScratchpadCell = ScratchpadCodeCell | ScratchpadTextCell;

export type CellExecution = {
  readonly cellId: string;
  readonly source: string;
  readonly outputs: readonly Output[];
  readonly durationMs: number;
  readonly timestamp: number;
};

export type ConsoleEntry = {
  readonly id: string;
  readonly cellId: string;
  readonly kind: 'log' | 'error' | 'result';
  readonly text: string;
  readonly timestamp: number;
};

export type CellCommand = 'run-all' | 'reset-all';

export type WorkbenchState = {
  readonly panel: string | null;
  readonly drawer: string | null;
  readonly commandsOpen: boolean;
  readonly cells: readonly ScratchpadCell[];
  readonly executions: readonly CellExecution[];
  readonly logs: readonly ConsoleEntry[];
  readonly runningCount: number;
};

type Listener = () => void;
type CommandListener = (command: CellCommand) => void;

const MAX_LOGS = 200;

let nextCellNumber = 1;
let nextLogNumber = 1;
let commandVersion = 0;
let lastRunAllVersion = 0;
let lastResetAllVersion = 0;

const initialState: WorkbenchState = {
  panel: null,
  drawer: null,
  commandsOpen: false,
  cells: [],
  executions: [],
  logs: [],
  runningCount: 0,
};

let state = initialState;
let session = new AbortController();

// Client-side navigation can replace a notebook while its cells are still running.
export function notebookSignal() {
  return session.signal;
}

export function resetWorkbench() {
  session.abort();
  session = new AbortController();
  lastResetAllVersion = ++commandVersion;
  setState(() => initialState);
}

const listeners = new Set<Listener>();
const commandListeners = new Set<CommandListener>();

function emit() {
  for (const listener of listeners) listener();
}

function setState(updater: (current: WorkbenchState) => WorkbenchState) {
  const next = updater(state);
  if (next === state) return;
  state = next;
  emit();
}

function subscribe(listener: Listener) {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

function getSnapshot(): WorkbenchState {
  return state;
}

export function subscribeCellCommand(listener: CommandListener): () => void {
  commandListeners.add(listener);
  return () => {
    commandListeners.delete(listener);
  };
}

export function openPanel(panel: string | null) {
  setState((current) => (current.panel === panel ? current : { ...current, panel }));
}

export function togglePanel(panel: string) {
  setState((current) => ({ ...current, panel: current.panel === panel ? null : panel }));
}

export function openDrawer(drawer: string | null) {
  setState((current) => (current.drawer === drawer ? current : { ...current, drawer }));
}

export function toggleDrawer(drawer: string) {
  setState((current) => ({ ...current, drawer: current.drawer === drawer ? null : drawer }));
}

export function setCommandsOpen(commandsOpen: boolean) {
  setState((current) => (current.commandsOpen === commandsOpen ? current : { ...current, commandsOpen }));
}

export function addCodeCell(code = '', title?: string): string {
  const id = `scratch-code-${nextCellNumber++}`;
  const cell: ScratchpadCodeCell = { id, kind: 'code', initialCode: code, code, title };
  setState((current) => ({ ...current, cells: [...current.cells, cell] }));
  return id;
}

export function addTextCell(text = ''): string {
  const id = `scratch-text-${nextCellNumber++}`;
  const cell: ScratchpadTextCell = { id, kind: 'text', text };
  setState((current) => ({ ...current, cells: [...current.cells, cell] }));
  return id;
}

export function updateScratchpadCell(id: string, patch: { code?: string; text?: string }) {
  setState((current) => ({
    ...current,
    cells: current.cells.map((cell) => {
      if (cell.id !== id) return cell;
      if (cell.kind === 'code' && patch.code !== undefined) return { ...cell, code: patch.code };
      if (cell.kind === 'text' && patch.text !== undefined) return { ...cell, text: patch.text };
      return cell;
    }),
  }));
}

export function moveScratchpadCell(id: string, direction: 'up' | 'down') {
  setState((current) => {
    const index = current.cells.findIndex((cell) => cell.id === id);
    if (index < 0) return current;
    const target = direction === 'up' ? index - 1 : index + 1;
    if (target < 0 || target >= current.cells.length) return current;
    const next = [...current.cells];
    const [item] = next.splice(index, 1);
    if (!item) return current;
    next.splice(target, 0, item);
    return { ...current, cells: next };
  });
}

export function removeScratchpadCell(id: string) {
  setState((current) => ({
    ...current,
    cells: current.cells.filter((cell) => cell.id !== id),
    executions: current.executions.filter((entry) => entry.cellId !== id),
  }));
}

export function setCellRunning(delta: 1 | -1) {
  setState((current) => ({ ...current, runningCount: Math.max(0, current.runningCount + delta) }));
}

export function recordExecution(execution: CellExecution) {
  const newLogs: ConsoleEntry[] = [];
  for (const output of execution.outputs) {
    if (output.kind === 'log' || output.kind === 'error' || output.kind === 'result') {
      newLogs.push({
        id: `log-${nextLogNumber++}`,
        cellId: execution.cellId,
        kind: output.kind,
        text: output.text,
        timestamp: execution.timestamp,
      });
    }
  }

  setState((current) => {
    const executions = [execution, ...current.executions.filter((entry) => entry.cellId !== execution.cellId)];
    const logs = newLogs.length > 0 ? [...current.logs, ...newLogs].slice(-MAX_LOGS) : current.logs;
    return { ...current, executions, logs };
  });
}

export function clearLogs() {
  setState((current) => (current.logs.length === 0 ? current : { ...current, logs: [] }));
}

export function hasPendingRunAll(): boolean {
  return lastRunAllVersion > lastResetAllVersion;
}

export function runAllCells() {
  lastRunAllVersion = ++commandVersion;
  for (const listener of commandListeners) listener('run-all');
}

export function resetAllCells() {
  lastResetAllVersion = ++commandVersion;
  for (const listener of commandListeners) listener('reset-all');
}

export function useNotebookWorkbench() {
  const snapshot = useSyncExternalStore(subscribe, getSnapshot, getSnapshot);
  return {
    state: snapshot,
    openPanel,
    togglePanel,
    openDrawer,
    toggleDrawer,
    setCommandsOpen,
    addCodeCell,
    addTextCell,
    updateScratchpadCell,
    moveScratchpadCell,
    removeScratchpadCell,
    clearLogs,
    runAllCells,
    resetAllCells,
  };
}

export function scrollToCell(id: string, { focus = true }: { focus?: boolean } = {}) {
  if (typeof document === 'undefined') return;
  const target = document.getElementById(id);
  if (!target) return;
  target.scrollIntoView({ behavior: 'smooth', block: 'start' });
  if (focus) target.focus({ preventScroll: true });
}

export function focusAdjacentCell(from: HTMLElement | null, direction: 'prev' | 'next'): boolean {
  if (typeof document === 'undefined' || !from) return false;
  const current = from.closest<HTMLElement>('[data-slot="cell"]');
  const root = current?.closest<HTMLElement>('[data-slot="notebook"]') ?? document;
  if (!current) return false;
  const cells = Array.from(root.querySelectorAll<HTMLElement>('[data-slot="cell"]'));
  const index = cells.indexOf(current);
  const target = cells[direction === 'prev' ? index - 1 : index + 1];
  if (!target) return false;
  target.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
  target.focus({ preventScroll: true });
  return true;
}
