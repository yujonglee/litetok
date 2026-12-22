import { MotionProvider } from '@stopdividingbyfour/ui/lib/motion';
import { focusRing } from '@stopdividingbyfour/ui/lib/styles';
import { cn, mergeRefs } from '@stopdividingbyfour/ui/lib/utils';
import { ChevronRight, Pencil } from 'lucide-react';
import { useCallback, useEffect, useId, useRef, useState, type ComponentProps, type FocusEvent } from 'react';
import * as Cell from '../components/cell.tsx';
import { CodeEditor } from '../components/code-editor.tsx';
import { Outputs } from '../components/outputs.tsx';
import { useRunnable, type RunnableProps } from './runnable-code.tsx';

export type CodeCellProps = RunnableProps &
  Omit<ComponentProps<'section'>, 'children'> & {
    defaultCollapsed?: boolean;
  };

export function CodeCell({
  code,
  lang,
  html,
  output,
  loadKernel,
  registry,
  defaultCollapsed = false,
  ref,
  ...props
}: CodeCellProps) {
  const sectionRef = useRef<HTMLElement>(null);
  const codeId = useId();
  const [collapsed, setCollapsed] = useState(defaultCollapsed);
  const [editing, setEditing] = useState(false);
  const [pendingFocus, setPendingFocus] = useState(false);
  const [resetKey, setResetKey] = useState(0);

  const { source, setSource, outputs, revision, reset, control } = useRunnable({ code, output, loadKernel });
  const modified = source !== code;

  const handleReset = () => {
    reset();
    setResetKey((key) => key + 1);
    setCollapsed(defaultCollapsed);
  };

  const handleEditorBlur = (event: FocusEvent<HTMLDivElement>) => {
    if (!event.currentTarget.contains(event.relatedTarget)) {
      setEditing(false);
    }
  };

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
      <Cell.Root
        ref={mergeRefs(sectionRef, ref)}
        data-editable="true"
        data-editing={editing ? 'true' : undefined}
        data-code-collapsed={collapsed ? 'true' : 'false'}
        data-cell-edit={modified ? source : undefined}
        {...props}
      >
        <Cell.Gutter />
        <Cell.Body variant="editable">
          <Cell.Toolbar
            copyText={source}
            codeCollapsed={collapsed}
            editing={editing}
            modified={modified}
            onToggleCode={() => setCollapsed((current) => !current)}
            onEdit={focusEditor}
            onReset={handleReset}
          />
          <Cell.Source data-state={collapsed ? 'collapsed' : 'expanded'}>
            {!collapsed && (
              <span
                aria-hidden="true"
                className={cn(
                  'pointer-events-none absolute top-2 right-3 hidden items-center gap-1 rounded px-1.5 py-0.5 font-mono text-[11px] transition-opacity select-none sm:inline-flex',
                  'group-hover/cell:opacity-0 group-focus-within/cell:opacity-0',
                  modified ? 'bg-primary/12 text-primary' : 'text-muted-foreground/70',
                )}
              >
                <Pencil className="size-3" />
                {modified ? 'Modified' : 'Editable'}
              </span>
            )}
            <Cell.RunButton {...control} />
            {collapsed && (
              <button
                type="button"
                data-slot="cell-code-toggle"
                aria-expanded={false}
                aria-controls={codeId}
                onClick={focusEditor}
                className={cn(
                  'flex min-w-0 flex-1 cursor-pointer items-center gap-2 self-center rounded px-1.5 py-1 text-left font-mono text-xs text-muted-foreground transition-colors hover:bg-muted/60 hover:text-foreground',
                  focusRing,
                )}
              >
                <ChevronRight aria-hidden="true" className="size-3.5 shrink-0" />
                <span className="font-medium text-foreground">Show code</span>
                <span className="truncate text-muted-foreground">
                  {lineCount} {lineCount === 1 ? 'line' : 'lines'}
                </span>
              </button>
            )}
            <div
              id={codeId}
              hidden={collapsed}
              className="min-w-0 flex-1"
              onFocus={() => setEditing(true)}
              onBlur={handleEditorBlur}
            >
              <CodeEditor
                key={resetKey}
                value={source}
                onChange={setSource}
                lang={lang}
                label="Code cell"
                fallback={html}
                className="pt-0.5"
              />
            </div>
          </Cell.Source>
          {outputs.length > 0 && (
            <Cell.Output>
              <Outputs key={resetKey} outputs={outputs} revision={revision} registry={registry} />
            </Cell.Output>
          )}
        </Cell.Body>
      </Cell.Root>
    </MotionProvider>
  );
}
