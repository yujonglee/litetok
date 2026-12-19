import * as Notebook from '@litetok/notebook-react/notebook';
import { TerminalRepl, VariablesView } from '@litetok/notebook-react/panels';
import { openDrawer, toggleDrawer, useNotebookWorkbench } from '@litetok/notebook-react/workbench';
import { Badge } from '@litetok/ui/components/badge';
import { Braces, SquareTerminal } from 'lucide-react';
import { loadKernel } from './Runnable';
import { kernelModules } from './templates';

export type NotebookStatusbarProps = {
  metadata?: readonly string[];
  status?: string;
};

const replPreamble = "import { Tokenizer, estimateSingleUser, requestModels, tokenizers } from 'litetok';";

export function NotebookStatusbar({ metadata = [], status }: NotebookStatusbarProps) {
  const { state } = useNotebookWorkbench();
  const isRunning = state.runningCount > 0;

  return (
    <>
      <Notebook.Drawer
        open={state.drawer !== null}
        aria-label={state.drawer === 'terminal' ? 'Terminal REPL' : 'Variables'}
      >
        <Notebook.DrawerHeader>
          <Notebook.DrawerTitle>
            {state.drawer === 'terminal' ? (
              <>
                <SquareTerminal aria-hidden="true" />
                <span>Terminal REPL (litetok/wasm)</span>
              </>
            ) : (
              <>
                <Braces aria-hidden="true" />
                <span>Variables &amp; Kernel Scope</span>
              </>
            )}
          </Notebook.DrawerTitle>
          <Notebook.DrawerClose onClick={() => openDrawer(null)} />
        </Notebook.DrawerHeader>
        <Notebook.DrawerBody>
          {state.drawer === 'variables' && <VariablesView modules={kernelModules} />}
          {state.drawer === 'terminal' && (
            <TerminalRepl
              loadKernel={loadKernel}
              preamble={replPreamble}
              placeholder="new Tokenizer('o200k_base').countEstimate('Hello, world!')"
            />
          )}
        </Notebook.DrawerBody>
      </Notebook.Drawer>

      <Notebook.Statusbar>
        <Notebook.StatusbarButton active={state.drawer === 'variables'} onClick={() => toggleDrawer('variables')}>
          <Braces aria-hidden="true" />
          <span>Variables</span>
          {state.executions.length > 0 && (
            <Badge variant="secondary" className="h-4 px-1.5 font-mono text-[10px]">
              {state.executions.length}
            </Badge>
          )}
        </Notebook.StatusbarButton>

        <Notebook.StatusbarButton active={state.drawer === 'terminal'} onClick={() => toggleDrawer('terminal')}>
          <SquareTerminal aria-hidden="true" />
          <span>Terminal</span>
          {state.logs.length > 0 && (
            <Badge variant="secondary" className="h-4 px-1.5 font-mono text-[10px]">
              {state.logs.length}
            </Badge>
          )}
        </Notebook.StatusbarButton>

        {metadata.length > 0 && (
          <Notebook.StatusbarItem className="flex-1 flex-wrap justify-center gap-x-5 gap-y-0.5 font-mono text-xs text-subtle-foreground max-lg:order-last max-lg:basis-full">
            {metadata.map((item) => (
              <span key={item}>{item}</span>
            ))}
          </Notebook.StatusbarItem>
        )}

        {(status || isRunning) && (
          <Notebook.StatusbarItem
            className={metadata.length > 0 ? 'ml-auto font-mono text-xs lg:ml-0' : 'ml-auto font-mono text-xs'}
          >
            <span
              aria-hidden="true"
              className={`size-1.5 rounded-full ${isRunning ? 'animate-pulse bg-primary' : 'bg-chart-3'}`}
            />
            <span role="status" aria-live="polite">
              {isRunning ? `Running (${state.runningCount})` : status}
            </span>
          </Notebook.StatusbarItem>
        )}
      </Notebook.Statusbar>
    </>
  );
}
