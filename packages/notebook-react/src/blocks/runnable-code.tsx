import type { HighlightedHtml, Kernel, Lang, Output } from '@stopdividingbyfour/notebook-core';
import { Button } from '@stopdividingbyfour/ui/components/button';
import { MotionProvider, snappySpring } from '@stopdividingbyfour/ui/lib/motion';
import { Play } from 'lucide-react';
import * as m from 'motion/react-m';
import { useState, useTransition } from 'react';
import { useIsClient } from 'usehooks-ts';
import { CodeEditor } from '../components/code-editor.tsx';
import { Outputs } from '../components/outputs.tsx';
import type { AnyDisplayRegistry } from '../components/registry.tsx';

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
  const ready = useIsClient();
  const [source, setSource] = useState(code);
  const [outputs, setOutputs] = useState(output);
  const [revision, setRevision] = useState(0);
  const [running, startRun] = useTransition();

  const warm = () => {
    loadKernel().catch(() => {});
  };

  const run = () => {
    startRun(async () => {
      const next = await loadKernel().then(
        (kernel) => kernel(source),
        (error: unknown): readonly Output[] => [{ kind: 'error', text: `the kernel could not load: ${error}` }],
      );
      startRun(() => {
        setOutputs(next);
        setRevision((count) => count + 1);
      });
    });
  };

  const reset = () => {
    setSource(code);
    setOutputs(output);
    setRevision((count) => count + 1);
  };

  return {
    source,
    setSource,
    outputs,
    revision,
    reset,
    control: { onClick: run, onPointerEnter: warm, onFocus: warm, disabled: !ready || running },
    running,
  };
}

export function RunnableCode({ id, lang, html, registry, ...runnable }: RunnableProps) {
  const { source, setSource, outputs, revision, control, running } = useRunnable(runnable);

  return (
    <MotionProvider>
      <div
        id={id}
        data-editable="true"
        data-cell-edit={source !== runnable.code ? source : undefined}
        className="relative flex flex-col gap-3 bg-toolbar/55 py-2.5 pr-3 pl-4 transition-[background-color,box-shadow] before:pointer-events-none before:absolute before:inset-y-0 before:left-0 before:w-[3px] before:bg-primary/45 before:transition-colors hover:before:bg-primary/80 focus-within:bg-toolbar/80 focus-within:ring-2 focus-within:ring-primary/35 focus-within:ring-inset focus-within:before:bg-primary dark:bg-toolbar/85 dark:focus-within:bg-toolbar sm:flex-row sm:items-start sm:py-3 sm:pr-4 sm:pl-5"
      >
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
        className="border-t border-divider px-3 py-2.5 sm:px-4 sm:py-3"
      />
    </MotionProvider>
  );
}
