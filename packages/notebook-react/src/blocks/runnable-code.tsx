import type { HighlightedHtml, Kernel, Lang, Output } from '@stopdividingbyfour/notebook-core';
import { Button } from '@stopdividingbyfour/ui/components/button';
import { MotionProvider, snappySpring, useHydrated } from '@stopdividingbyfour/ui/lib/motion';
import { cn } from '@stopdividingbyfour/ui/lib/utils';
import { Play } from 'lucide-react';
import * as m from 'motion/react-m';
import { useRef, useState, useTransition, type ComponentProps } from 'react';
import { CodeEditor } from '../components/code-editor.tsx';
import { freshOutputs, Outputs, reconcileOutputs } from '../components/outputs.tsx';
import type { AnyDisplayRegistry } from '../components/registry.tsx';
import { outcomeOf, runButtonState, runStatus, type RunOutcome } from './run-state.ts';

export type RunnableProps = {
  id?: string;
  code: string;
  lang: Lang;
  html?: HighlightedHtml;
  output: readonly Output[];
  loadKernel: () => Promise<Kernel>;
  registry?: AnyDisplayRegistry;
};

// Starts from the code and its build-time output. The kernel downloads on the first run, or
// earlier through `warm` when the reader reaches for the run control.
export function useRunnable({ code, output, loadKernel }: Pick<RunnableProps, 'code' | 'output' | 'loadKernel'>) {
  const ready = useHydrated();
  const [source, setSource] = useState(code);
  const [{ outputs, revision, epoch, outcome }, setResult] = useState(() => ({
    outputs: freshOutputs(output, 0),
    revision: 0,
    epoch: 0,
    outcome: undefined as RunOutcome | undefined,
  }));
  const currentEpoch = useRef(0);
  const [running, startRun] = useTransition();

  const warm = () => {
    loadKernel().catch(() => {});
  };

  const run = () => {
    if (running) return;
    const startedIn = currentEpoch.current;
    startRun(async () => {
      const next = await loadKernel().then(
        (kernel) => kernel(source),
        (error: unknown): readonly Output[] => [{ kind: 'error', text: `the kernel could not load: ${error}` }],
      );
      // A reset while this ran has already replaced its result.
      if (currentEpoch.current !== startedIn) return;
      startRun(() => {
        setResult((current) => {
          const revision = current.revision + 1;
          return {
            ...current,
            revision,
            outputs: reconcileOutputs(current.outputs, next, revision),
            outcome: outcomeOf(next),
          };
        });
      });
    });
  };

  const reset = () => {
    setSource(code);
    const epoch = ++currentEpoch.current;
    setResult(({ revision }) => ({
      epoch,
      revision: revision + 1,
      outputs: freshOutputs(output, revision + 1),
      outcome: undefined,
    }));
  };

  return {
    source,
    setSource,
    outputs,
    revision,
    /** Changes on reset. Key uncontrolled children by it to discard their local state. */
    epoch,
    reset,
    control: { onClick: run, onPointerEnter: warm, onFocus: warm, ...runButtonState(ready, running) },
    running,
    status: runStatus(running, outcome),
  };
}

// Stays mounted between runs: a live region added together with its text may not be announced.
export function RunStatus({ children }: { children: string }) {
  return (
    <span data-slot="run-status" role="status" className="sr-only">
      {children}
    </span>
  );
}

export type RunnableCodeProps = RunnableProps & Omit<ComponentProps<'div'>, 'children'>;

export function RunnableCode({
  code,
  lang,
  html,
  output,
  loadKernel,
  registry,
  className,
  ...props
}: RunnableCodeProps) {
  const { source, setSource, outputs, revision, control, running, status } = useRunnable({ code, output, loadKernel });

  return (
    <MotionProvider>
      <div data-slot="runnable-code" data-editable="true" className={cn('min-w-0', className)} {...props}>
        <div className="relative flex flex-col gap-3 bg-muted/50 py-2.5 pr-3 pl-4 transition-[background-color,box-shadow] before:pointer-events-none before:absolute before:inset-y-0 before:left-0 before:w-[3px] before:bg-primary/45 before:transition-colors hover:before:bg-primary/80 focus-within:bg-muted focus-within:ring-2 focus-within:ring-ring/35 focus-within:ring-inset focus-within:before:bg-primary sm:flex-row sm:items-start sm:py-3 sm:pr-4 sm:pl-5">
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
            render={<m.button whileTap={running ? undefined : { scale: 0.95 }} transition={snappySpring} />}
            {...control}
            className="rounded-full px-3 aria-disabled:cursor-progress aria-disabled:opacity-50 aria-disabled:hover:bg-primary max-sm:self-end"
          >
            <Play aria-hidden="true" className="fill-current" />
            {running ? 'Running' : 'Run'}
          </Button>
          <RunStatus>{status}</RunStatus>
        </div>
        <Outputs
          outputs={outputs}
          revision={revision}
          registry={registry}
          className="border-t border-border px-3 py-2.5 sm:px-4 sm:py-3"
        />
      </div>
    </MotionProvider>
  );
}
