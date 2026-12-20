import type { HighlightedHtml, Kernel, Lang, Output } from '@litetok/notebook-core';
import { Button } from '@litetok/ui/components/button';
import { MotionProvider, snappySpring } from '@litetok/ui/lib/motion';
import { Play } from 'lucide-react';
import * as m from 'motion/react-m';
import { useCallback, useEffect, useRef, useState, useTransition } from 'react';
import { useIsClient } from 'usehooks-ts';
import { CodeEditor } from '../components/code-editor.tsx';
import { Outputs } from '../components/outputs.tsx';
import type { AnyDisplayRegistry } from '../components/registry.tsx';
import {
  hasPendingRunAll,
  notebookSignal,
  recordExecution,
  setCellRunning,
  subscribeCellCommand,
} from '../workbench.ts';

export type RunnableProps = {
  code: string;
  lang: Lang;
  html?: HighlightedHtml;
  output: readonly Output[];
  loadKernel: () => Promise<Kernel>;
  registry?: AnyDisplayRegistry;
  cellId?: string;
  onSourceChange?: (next: string) => void;
  runOnPending?: boolean;
};

// Starts from the code and its build-time output. The kernel downloads on the first run, or
// earlier through `warm` when the reader reaches for the run control.
export function useRunnable({
  code,
  output,
  loadKernel,
  cellId,
  onSourceChange,
  onReset,
  runOnPending = true,
}: Pick<RunnableProps, 'code' | 'output' | 'loadKernel' | 'cellId' | 'onSourceChange' | 'runOnPending'> & {
  onReset?: () => void;
}) {
  const ready = useIsClient();
  const [source, setSourceState] = useState(code);
  const [outputs, setOutputs] = useState(output);
  const [revision, setRevision] = useState(0);
  const [running, startRun] = useTransition();

  const sourceRef = useRef(source);
  sourceRef.current = source;

  const setSource = useCallback(
    (next: string) => {
      setSourceState(next);
      onSourceChange?.(next);
    },
    [onSourceChange],
  );

  const warm = useCallback(() => {
    loadKernel().catch(() => {});
  }, [loadKernel]);

  const run = useCallback(
    () =>
      startRun(async () => {
        const signal = notebookSignal();
        const currentSource = sourceRef.current;
        const startedAt = performance.now();
        setCellRunning(1);
        try {
          const next = await loadKernel().then(
            (kernel) => kernel(currentSource),
            (error: unknown): readonly Output[] => [{ kind: 'error', text: `the kernel could not load: ${error}` }],
          );
          if (signal.aborted) return;
          const durationMs = performance.now() - startedAt;
          recordExecution({
            cellId: cellId ?? 'code-cell',
            source: currentSource,
            outputs: next,
            durationMs,
            timestamp: Date.now(),
          });
          startRun(() => {
            setOutputs(next);
            setRevision((count) => count + 1);
          });
        } finally {
          if (!signal.aborted) setCellRunning(-1);
        }
      }),
    [loadKernel, cellId],
  );

  const reset = useCallback(() => {
    setSource(code);
    setOutputs(output);
    setRevision((count) => count + 1);
    onReset?.();
  }, [code, output, setSource, onReset]);

  useEffect(() => {
    if (runOnPending && hasPendingRunAll()) run();
    return subscribeCellCommand((command) => {
      if (command === 'run-all') run();
      else if (command === 'reset-all') reset();
    });
  }, [run, reset, runOnPending]);

  const dirty = source !== code || revision > 0;

  return {
    source,
    setSource,
    outputs,
    revision,
    run,
    reset,
    dirty,
    control: { onClick: run, onPointerEnter: warm, onFocus: warm, disabled: !ready || running },
    running,
  };
}

export function RunnableCode({ lang, html, registry, ...runnable }: RunnableProps) {
  const { source, setSource, outputs, revision, control, running } = useRunnable({
    ...runnable,
    cellId: runnable.cellId ?? 'quickstart',
  });

  return (
    <MotionProvider>
      <div className="flex flex-col gap-3 px-3 py-2.5 sm:flex-row sm:items-start sm:px-4 sm:py-3">
        <CodeEditor
          value={source}
          onChange={setSource}
          lang={lang}
          label="Runnable code"
          fallback={html}
          className="flex-1"
        />
        <Button
          size="xs"
          data-slot="cell-run-button"
          render={<m.button whileTap={{ scale: 0.95 }} transition={snappySpring} />}
          {...control}
          className="rounded-full px-3 disabled:cursor-progress max-sm:self-end"
        >
          <Play className="fill-current" />
          {running ? 'Running' : 'Run'}
        </Button>
      </div>
      <Outputs
        outputs={outputs}
        revision={revision}
        registry={registry}
        className="border-t border-border px-3 py-2.5 sm:px-4 sm:py-3"
      />
    </MotionProvider>
  );
}
