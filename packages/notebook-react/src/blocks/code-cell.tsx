import { MotionProvider } from '@litetok/ui/lib/motion';
import { ChevronRight } from 'lucide-react';
import { useCallback, useEffect, useId, useRef, useState, type ComponentProps } from 'react';
import * as Cell from '../components/cell.tsx';
import { CodeEditor } from '../components/code-editor.tsx';
import { Outputs } from '../components/outputs.tsx';
import { useRunnable, type RunnableProps } from './runnable-code.tsx';

export type CodeCellProps = RunnableProps &
  Omit<ComponentProps<'section'>, 'children'> & {
    defaultCollapsed?: boolean;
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
  defaultCollapsed = false,
  onSourceChange,
  onMoveUp,
  onMoveDown,
  onDelete,
  id,
  ...props
}: CodeCellProps) {
  const sectionRef = useRef<HTMLElement>(null);
  const codeId = useId();
  const [collapsed, setCollapsed] = useState(defaultCollapsed);
  const [pendingFocus, setPendingFocus] = useState(false);

  const handleReset = useCallback(() => {
    setCollapsed(defaultCollapsed);
  }, [defaultCollapsed]);

  const { source, setSource, outputs, revision, reset, control } = useRunnable({
    code,
    output,
    loadKernel,
    cellId: cellId ?? id,
    onSourceChange,
    onReset: handleReset,
    runOnPending: !onDelete,
  });

  const focusEditorElement = useCallback(() => {
    const editor =
      sectionRef.current?.querySelector<HTMLElement>('.cm-content') ??
      sectionRef.current?.querySelector<HTMLElement>('[data-slot="code-editor"]');
    editor?.focus();
  }, []);

  const focusEditor = useCallback(() => {
    if (collapsed) {
      setCollapsed(false);
      setPendingFocus(true);
      return;
    }
    focusEditorElement();
  }, [collapsed, focusEditorElement]);

  useEffect(() => {
    if (!pendingFocus || collapsed) return;
    setPendingFocus(false);
    focusEditorElement();
  }, [pendingFocus, collapsed, focusEditorElement]);

  const lineCount = source.length === 0 ? 0 : source.split('\n').length;

  return (
    <MotionProvider>
      <Cell.Root ref={sectionRef} id={id} data-code-collapsed={collapsed ? 'true' : 'false'} {...props}>
        <Cell.Gutter />
        <Cell.Body variant="bare">
          <Cell.Toolbar
            copyText={source}
            codeCollapsed={collapsed}
            onToggleCode={() => setCollapsed((current) => !current)}
            onEdit={focusEditor}
            onReset={onDelete ? undefined : reset}
            onDelete={onDelete}
            onMoveUp={onMoveUp}
            onMoveDown={onMoveDown}
          />
          <Cell.Source data-state={collapsed ? 'collapsed' : 'expanded'}>
            <Cell.RunButton {...control} />
            {collapsed ? (
              <button
                type="button"
                data-slot="cell-code-toggle"
                aria-expanded={false}
                aria-controls={codeId}
                onClick={() => setCollapsed(false)}
                className="flex min-w-0 flex-1 cursor-pointer items-center gap-2 self-center rounded px-1.5 py-1 text-left font-mono text-xs text-muted-foreground transition-colors hover:bg-muted/60 hover:text-foreground"
              >
                <ChevronRight aria-hidden="true" className="size-3.5 shrink-0" />
                <span className="font-medium text-foreground">Show code</span>
                <span className="truncate text-muted-foreground">
                  {lineCount} {lineCount === 1 ? 'line' : 'lines'}
                </span>
              </button>
            ) : (
              <div id={codeId} className="min-w-0 flex-1">
                <CodeEditor
                  value={source}
                  onChange={setSource}
                  lang={lang}
                  label="Code cell"
                  fallback={html}
                  className="pt-0.5"
                />
              </div>
            )}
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
