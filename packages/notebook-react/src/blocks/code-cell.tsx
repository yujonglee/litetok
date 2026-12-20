import { MotionProvider } from '@litetok/ui/lib/motion';
import { useRef, type ComponentProps } from 'react';
import * as Cell from '../components/cell.tsx';
import { CodeEditor } from '../components/code-editor.tsx';
import { Outputs } from '../components/outputs.tsx';
import { useRunnable, type RunnableProps } from './runnable-code.tsx';

export type CodeCellProps = RunnableProps &
  Omit<ComponentProps<'section'>, 'children'> & {
    onMoveUp?: () => void;
    onMoveDown?: () => void;
    onDelete?: () => void;
  };

export function CodeCell({
  code,
  lang,
  html,
  output,
  loadKernel,
  registry,
  cellId,
  onSourceChange,
  onMoveUp,
  onMoveDown,
  onDelete,
  id,
  ...props
}: CodeCellProps) {
  const sectionRef = useRef<HTMLElement>(null);
  const { source, setSource, outputs, revision, reset, control } = useRunnable({
    code,
    output,
    loadKernel,
    cellId: cellId ?? id,
    onSourceChange,
    runOnPending: !onDelete,
  });

  const focusEditor = () => {
    const editor =
      sectionRef.current?.querySelector<HTMLElement>('.cm-content') ??
      sectionRef.current?.querySelector<HTMLElement>('[data-slot="code-editor"]');
    editor?.focus();
  };

  return (
    <MotionProvider>
      <Cell.Root ref={sectionRef} id={id} {...props}>
        <Cell.Gutter />
        <Cell.Body variant="bare">
          <Cell.Toolbar
            copyText={source}
            onEdit={focusEditor}
            onReset={onDelete ? undefined : reset}
            onDelete={onDelete}
            onMoveUp={onMoveUp}
            onMoveDown={onMoveDown}
          />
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
              <Outputs outputs={outputs} revision={revision} registry={registry} />
            </Cell.Output>
          )}
        </Cell.Body>
      </Cell.Root>
    </MotionProvider>
  );
}
