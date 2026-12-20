import type { NotebookSection } from '@litetok/notebook-react/hotkeys';
import * as Notebook from '@litetok/notebook-react/notebook';
import {
  addCodeCell,
  addTextCell,
  openDrawer,
  openPanel,
  resetAllCells,
  runAllCells,
  scrollToCell,
  setCommandsOpen,
  useNotebookWorkbench,
} from '@litetok/notebook-react/workbench';
import * as CommandPalette from '@litetok/ui/components/command-palette';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@litetok/ui/components/dropdown-menu';
import { Kbd } from '@litetok/ui/components/kbd';
import {
  Braces,
  ChevronDown,
  Code,
  Copy,
  Download,
  FileText,
  Folder,
  Hash,
  KeyRound,
  ListTree,
  LoaderCircle,
  Moon,
  Play,
  Plus,
  RotateCcw,
  ScanEye,
  Search,
  SquareTerminal,
  Table,
  TextSearch,
} from 'lucide-react';
import { codeTemplates, datasetFiles } from './templates';

function copyText(text: string) {
  void navigator.clipboard?.writeText(text).catch(() => {});
}

declare global {
  interface Window {
    theme?: {
      setTheme: (theme?: 'auto' | 'light' | 'dark') => void;
      getTheme: () => 'auto' | 'light' | 'dark';
    };
  }
}

export function NotebookToolbar({ sections }: { sections: readonly NotebookSection[] }) {
  const { state } = useNotebookWorkbench();
  const isRunning = state.runningCount > 0;

  const toggleTheme = () => {
    const isDark = document.documentElement.classList.contains('dark');
    window.theme?.setTheme(isDark ? 'light' : 'dark');
  };

  return (
    <>
      <Notebook.Toolbar>
        <Notebook.ToolbarButton
          active={state.commandsOpen}
          className="gap-2 bg-surface"
          aria-label="Open command palette"
          onClick={() => setCommandsOpen(true)}
        >
          <Search aria-hidden="true" />
          <span>Commands</span>
          <Kbd className="hidden sm:inline-flex">⌘K</Kbd>
        </Notebook.ToolbarButton>

        <div className="inline-flex shrink-0 items-center">
          <Notebook.ToolbarButton
            className="rounded-r-none pr-1.5"
            onClick={() => {
              const template = codeTemplates[0];
              if (template) addCodeCell(template.code, template.label);
            }}
          >
            <Plus aria-hidden="true" />
            <span>Code</span>
          </Notebook.ToolbarButton>
          <DropdownMenu>
            <DropdownMenuTrigger
              render={
                <Notebook.ToolbarButton
                  aria-label="Choose code cell template"
                  className="rounded-l-none px-1.5 text-muted-foreground"
                />
              }
            >
              <ChevronDown aria-hidden="true" className="size-3.5" />
            </DropdownMenuTrigger>
            <DropdownMenuContent align="start" className="min-w-60">
              <DropdownMenuGroup>
                <DropdownMenuLabel>Insert code cell</DropdownMenuLabel>
                {codeTemplates.map((template) => (
                  <DropdownMenuItem
                    key={template.id}
                    onClick={() => addCodeCell(template.code, template.label)}
                    className="flex flex-col items-start gap-0.5 py-1.5"
                  >
                    <span className="font-medium text-foreground">{template.label}</span>
                    <span className="text-xs text-muted-foreground">{template.description}</span>
                  </DropdownMenuItem>
                ))}
              </DropdownMenuGroup>
            </DropdownMenuContent>
          </DropdownMenu>
        </div>

        <Notebook.ToolbarButton onClick={() => addTextCell('')}>
          <Plus aria-hidden="true" />
          <span>Text</span>
        </Notebook.ToolbarButton>

        <div className="inline-flex shrink-0 items-center">
          <Notebook.ToolbarButton className="rounded-r-none pr-1.5" disabled={isRunning} onClick={runAllCells}>
            {isRunning ? <LoaderCircle aria-hidden="true" className="animate-spin" /> : <Play aria-hidden="true" />}
            <span>{isRunning ? 'Running…' : 'Run all'}</span>
          </Notebook.ToolbarButton>
          <DropdownMenu>
            <DropdownMenuTrigger
              render={
                <Notebook.ToolbarButton
                  aria-label="Run options"
                  className="rounded-l-none px-1.5 text-muted-foreground"
                />
              }
            >
              <ChevronDown aria-hidden="true" className="size-3.5" />
            </DropdownMenuTrigger>
            <DropdownMenuContent align="start" className="min-w-48">
              <DropdownMenuItem onClick={runAllCells}>
                <Play aria-hidden="true" />
                Run all cells
              </DropdownMenuItem>
              <DropdownMenuSeparator />
              <DropdownMenuItem onClick={resetAllCells}>
                <RotateCcw aria-hidden="true" />
                Reset all cells
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        </div>
      </Notebook.Toolbar>

      <CommandPalette.Root open={state.commandsOpen} onOpenChange={setCommandsOpen}>
        <CommandPalette.Content title="Notebook commands" description="Run actions, open panels, or jump to sections">
          <CommandPalette.Input placeholder="Search commands, panels, or sections..." />
          <CommandPalette.List>
            <CommandPalette.Group heading="Actions">
              <CommandPalette.Item label="Run all cells" keywords="execute kernel wasm" onSelect={runAllCells}>
                <Play aria-hidden="true" />
                <span>Run all cells</span>
              </CommandPalette.Item>
              <CommandPalette.Item label="Reset all cells" keywords="restore original output" onSelect={resetAllCells}>
                <RotateCcw aria-hidden="true" />
                <span>Reset all cells</span>
              </CommandPalette.Item>
              <CommandPalette.Item
                label="Add code cell"
                keywords="new scratchpad ts js"
                onSelect={() => {
                  const template = codeTemplates[0];
                  if (template) addCodeCell(template.code, template.label);
                }}
              >
                <Plus aria-hidden="true" />
                <span>Add code cell</span>
              </CommandPalette.Item>
              <CommandPalette.Item
                label="Add text cell"
                keywords="note markdown scratchpad"
                onSelect={() => addTextCell('')}
              >
                <FileText aria-hidden="true" />
                <span>Add text note</span>
              </CommandPalette.Item>
              <CommandPalette.Item
                label="Toggle dark / light theme"
                keywords="appearance color mode"
                onSelect={toggleTheme}
              >
                <Moon aria-hidden="true" />
                <span>Toggle dark / light theme</span>
              </CommandPalette.Item>
            </CommandPalette.Group>

            <CommandPalette.Group heading="Panels & drawers">
              <CommandPalette.Item
                label="Table of contents"
                keywords="outline headings"
                onSelect={() => openPanel('toc')}
              >
                <ListTree aria-hidden="true" />
                <span>Table of contents</span>
              </CommandPalette.Item>
              <CommandPalette.Item label="Find in notebook" keywords="search text" onSelect={() => openPanel('find')}>
                <TextSearch aria-hidden="true" />
                <span>Find in notebook</span>
              </CommandPalette.Item>
              <CommandPalette.Item
                label="Code snippets"
                keywords="examples js python rust"
                onSelect={() => openPanel('snippets')}
              >
                <Code aria-hidden="true" />
                <span>Code snippets</span>
              </CommandPalette.Item>
              <CommandPalette.Item
                label="Live token inspector"
                keywords="estimate wasm playground"
                onSelect={() => openPanel('inspector')}
              >
                <ScanEye aria-hidden="true" />
                <span>Live token inspector</span>
              </CommandPalette.Item>
              <CommandPalette.Item
                label="Mocked provider endpoints"
                keywords="secrets api key anthropic openai"
                onSelect={() => openPanel('endpoints')}
              >
                <KeyRound aria-hidden="true" />
                <span>Mocked provider endpoints</span>
              </CommandPalette.Item>
              <CommandPalette.Item
                label="Files & kernel modules"
                keywords="json download import"
                onSelect={() => openPanel('files')}
              >
                <Folder aria-hidden="true" />
                <span>Files &amp; kernel modules</span>
              </CommandPalette.Item>
              <CommandPalette.Item
                label="Tokenizers & data explorer"
                keywords="table accuracy mape weights"
                onSelect={() => openPanel('data')}
              >
                <Table aria-hidden="true" />
                <span>Tokenizers &amp; data explorer</span>
              </CommandPalette.Item>
              <CommandPalette.Item
                label="Variables drawer"
                keywords="modules executions timings"
                onSelect={() => openDrawer('variables')}
              >
                <Braces aria-hidden="true" />
                <span>Variables drawer</span>
              </CommandPalette.Item>
              <CommandPalette.Item
                label="Terminal REPL"
                keywords="console eval javascript"
                onSelect={() => openDrawer('terminal')}
              >
                <SquareTerminal aria-hidden="true" />
                <span>Terminal REPL</span>
              </CommandPalette.Item>
            </CommandPalette.Group>

            <CommandPalette.Group heading="Sections">
              {sections.map((section) => (
                <CommandPalette.Item
                  key={section.id}
                  label={section.label}
                  keywords={`jump section ${section.id}`}
                  onSelect={() => scrollToCell(section.id)}
                >
                  <Hash aria-hidden="true" />
                  <span>{section.label}</span>
                </CommandPalette.Item>
              ))}
            </CommandPalette.Group>

            <CommandPalette.Group heading="Install & raw data">
              <CommandPalette.Item
                label="Copy npm install litetok"
                keywords="javascript node js"
                onSelect={() => copyText('npm install litetok')}
              >
                <Copy aria-hidden="true" />
                <span>Copy `npm install litetok`</span>
              </CommandPalette.Item>
              <CommandPalette.Item
                label="Copy pip install litetok"
                keywords="python pypi"
                onSelect={() => copyText('pip install litetok')}
              >
                <Copy aria-hidden="true" />
                <span>Copy `pip install litetok`</span>
              </CommandPalette.Item>
              <CommandPalette.Item
                label="Copy cargo add litetok"
                keywords="rust crate"
                onSelect={() => copyText('cargo add litetok')}
              >
                <Copy aria-hidden="true" />
                <span>Copy `cargo add litetok`</span>
              </CommandPalette.Item>
              {datasetFiles.map((file) => (
                <CommandPalette.Item
                  key={file.name}
                  label={`Download ${file.name}`}
                  keywords={file.description}
                  onSelect={() => {
                    const link = document.createElement('a');
                    link.href = file.href;
                    link.download = file.name;
                    link.click();
                  }}
                >
                  <Download aria-hidden="true" />
                  <span>Download {file.name}</span>
                </CommandPalette.Item>
              ))}
            </CommandPalette.Group>

            <CommandPalette.Empty />
          </CommandPalette.List>
        </CommandPalette.Content>
      </CommandPalette.Root>
    </>
  );
}
