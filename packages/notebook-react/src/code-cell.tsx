import type { ComponentProps } from 'react';
import * as Cell from './cell.tsx';
import { CodeEditor } from './code-editor.tsx';
import { MotionProvider } from './motion.tsx';
import { Outputs } from './outputs.tsx';
import { useRunnable, type RunnableProps } from './runnable-code.tsx';

export type CodeCellProps = RunnableProps & Omit<ComponentProps<'section'>, 'children'>;

export function CodeCell({ code, lang, html, output, loadKernel, ...props }: CodeCellProps) {
  const { source, setSource, outputs, revision, control } = useRunnable({ code, output, loadKernel });

  return (
    <MotionProvider>
      <Cell.Root {...props}>
        <Cell.Gutter />
        <Cell.Body variant="bare">
          <Cell.Toolbar copyText={source} />
          <Cell.Source>
            <Cell.RunButton {...control} />
            <CodeEditor
              value={source}
              onChange={setSource}
              lang={lang}
              label="Code cell"
              fallback={html}
              className="flex-1 pt-0.5"
            />
          </Cell.Source>
          {outputs.length > 0 && (
            <Cell.Output>
              <Outputs outputs={outputs} revision={revision} />
            </Cell.Output>
          )}
        </Cell.Body>
      </Cell.Root>
    </MotionProvider>
  );
}
