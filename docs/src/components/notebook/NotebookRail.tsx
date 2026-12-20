import * as Notebook from '@litetok/notebook-react/notebook';
import { FindInNotebook, TableOfContents } from '@litetok/notebook-react/panels';
import {
  addCodeCell,
  openPanel,
  scrollToCell,
  togglePanel,
  useNotebookWorkbench,
} from '@litetok/notebook-react/workbench';
import { Badge } from '@litetok/ui/components/badge';
import { Button } from '@litetok/ui/components/button';
import { Input } from '@litetok/ui/components/input';
import { Textarea } from '@litetok/ui/components/textarea';
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from '@litetok/ui/components/tooltip';
import {
  Check,
  Code,
  Copy,
  Download,
  Folder,
  KeyRound,
  ListTree,
  Plus,
  ScanEye,
  ShieldCheck,
  Table,
  TextSearch,
} from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import {
  codeSnippets,
  codeTemplates,
  dataCellLinks,
  datasetFiles,
  kernelModules,
  mockEndpoints,
  notebookFiles,
  type NotebookId,
} from './templates';

export type TokenizerSummary = {
  readonly name: string;
  readonly bytes: number;
  readonly mapePercent: number | null;
};

type PanelId = 'toc' | 'find' | 'snippets' | 'inspector' | 'endpoints' | 'files' | 'data';

const railItems: readonly {
  readonly id: PanelId;
  readonly label: string;
  readonly icon: typeof ListTree;
}[] = [
  { id: 'toc', label: 'Table of contents', icon: ListTree },
  { id: 'find', label: 'Find in notebook', icon: TextSearch },
  { id: 'snippets', label: 'Code snippets', icon: Code },
  { id: 'inspector', label: 'Live token inspector', icon: ScanEye },
  { id: 'endpoints', label: 'Mocked endpoints', icon: KeyRound },
  { id: 'files', label: 'Files & modules', icon: Folder },
  { id: 'data', label: 'Tokenizers & data', icon: Table },
];

type WasmModule = typeof import('../../lib/wasm');

function CopyIconButton({ text, label }: { text: string; label: string }) {
  const [copied, setCopied] = useState(false);

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {}
  };

  return (
    <Button size="xs" variant="ghost" aria-label={label} onClick={handleCopy}>
      {copied ? <Check aria-hidden="true" className="text-success" /> : <Copy aria-hidden="true" />}
      <span>{copied ? 'Copied' : 'Copy'}</span>
    </Button>
  );
}

function SnippetsPanel() {
  return (
    <div className="flex flex-col gap-3">
      {codeSnippets.map((snippet) => (
        <div key={snippet.id} className="flex flex-col gap-1.5 rounded-xl border border-border bg-card p-2.5">
          <div className="flex items-center justify-between gap-2">
            <span className="truncate text-xs font-medium text-foreground">{snippet.title}</span>
            <Badge variant="secondary" className="shrink-0 font-mono text-[10px]">
              {snippet.lang}
            </Badge>
          </div>
          <pre className="overflow-x-auto rounded-md bg-muted/60 p-2 font-mono text-[11px] leading-relaxed text-foreground">
            <code>{snippet.code}</code>
          </pre>
          <div className="flex items-center justify-end gap-1">
            <CopyIconButton text={snippet.code} label={`Copy ${snippet.title}`} />
            {snippet.runnable && (
              <Button size="xs" variant="secondary" onClick={() => addCodeCell(snippet.code, snippet.title)}>
                <Plus aria-hidden="true" />
                Insert cell
              </Button>
            )}
          </div>
        </div>
      ))}
    </div>
  );
}

function TokenInspectorPanel() {
  const [text, setText] = useState('One scan, 26 features, and 104 bytes of weights per tokenizer.');
  const [wasm, setWasm] = useState<WasmModule | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    import('../../lib/wasm')
      .then((mod) => {
        if (active) setWasm(mod);
      })
      .catch((err) => {
        if (active) setError(String(err));
      });
    return () => {
      active = false;
    };
  }, []);

  const byteLength = useMemo(() => new TextEncoder().encode(text).length, [text]);
  const charLength = useMemo(() => Array.from(text).length, [text]);

  const estimates = useMemo(() => {
    if (!wasm) return [];
    return wasm.tokenizers().map((name) => {
      const tokenizer = new wasm.Tokenizer(name);
      const count = tokenizer.countEstimate(text);
      return { name, family: tokenizer.family, count };
    });
  }, [wasm, text]);

  const requestEstimates = useMemo(() => {
    if (!wasm || !text.trim()) return [];
    return wasm.requestModels().map((model) => ({
      model,
      count: wasm.estimateSingleUser(model, text),
    }));
  }, [wasm, text]);

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-col gap-1.5">
        <label htmlFor="litetok-inspector-input" className="text-xs font-medium text-foreground">
          Sample UTF-8 text
        </label>
        <Textarea
          id="litetok-inspector-input"
          value={text}
          onChange={(event) => setText(event.target.value)}
          rows={4}
          placeholder="Type or paste any text..."
          className="min-h-20 resize-y bg-card font-mono text-xs"
        />
        <div className="flex items-center justify-between font-mono text-[11px] text-muted-foreground">
          <span>{charLength === 1 ? '1 char' : `${charLength} chars`}</span>
          <span>{byteLength === 1 ? '1 UTF-8 byte' : `${byteLength} UTF-8 bytes`}</span>
          <span>{Math.max(0, Math.round(charLength / 4))} chars÷4</span>
        </div>
      </div>

      {error && (
        <p role="alert" className="rounded-lg bg-destructive/10 p-2 text-xs text-destructive">
          Failed to load WASM estimator: {error}
        </p>
      )}

      {!wasm && !error && <p className="text-xs text-muted-foreground">Loading litetok/wasm…</p>}

      {wasm && (
        <>
          <div className="flex flex-col gap-1">
            <div className="text-[11px] font-semibold tracking-wide text-muted-foreground uppercase">
              Tokenizers ({estimates.length})
            </div>
            {estimates.map((row) => (
              <div
                key={row.name}
                className="flex items-center justify-between gap-2 rounded-lg bg-muted/50 px-2.5 py-1.5 text-xs"
              >
                <div className="flex min-w-0 items-center gap-1.5">
                  <span className="truncate font-mono font-medium text-foreground">{row.name}</span>
                  <Badge variant="outline" className="h-4 px-1 font-mono text-[10px]">
                    {row.family}
                  </Badge>
                </div>
                <span className="shrink-0 font-mono font-semibold text-primary">{row.count}</span>
              </div>
            ))}
          </div>

          {requestEstimates.length > 0 && (
            <div className="flex flex-col gap-1">
              <div className="text-[11px] font-semibold tracking-wide text-muted-foreground uppercase">
                Single-user request models
              </div>
              {requestEstimates.map((row) => (
                <div
                  key={row.model}
                  className="flex items-center justify-between gap-2 rounded-lg bg-muted/50 px-2.5 py-1.5 text-xs"
                >
                  <span className="truncate font-mono text-foreground">{row.model}</span>
                  <span className="shrink-0 font-mono font-semibold text-primary">{row.count}</span>
                </div>
              ))}
            </div>
          )}
        </>
      )}
    </div>
  );
}

function MockedEndpointsPanel() {
  const endpointTemplate = codeTemplates.find((template) => template.id === 'endpoints') ?? codeTemplates[0];
  return (
    <div className="flex flex-col gap-3">
      <div className="flex items-start gap-2 rounded-xl border border-border bg-card p-3 text-xs text-muted-foreground">
        <ShieldCheck aria-hidden="true" className="mt-0.5 size-4 shrink-0 text-success" />
        <p>
          No API keys are needed. Cells that import <code className="font-mono text-foreground">fetch</code> from{' '}
          <code className="font-mono text-foreground">&apos;notebook&apos;</code> are answered locally in-browser by{' '}
          <code className="font-mono text-foreground">litetok/wasm</code>; no network requests leave this page.
        </p>
      </div>

      <div className="flex flex-col gap-2">
        {mockEndpoints.map((endpoint) => (
          <div key={endpoint.url} className="flex flex-col gap-1.5 rounded-xl border border-border bg-card p-2.5">
            <div className="flex items-center gap-1.5">
              <Badge variant="secondary" className="font-mono text-[10px]">
                {endpoint.method}
              </Badge>
              <span className="truncate font-mono text-[11px] font-medium text-foreground">
                {new URL(endpoint.url).pathname}
              </span>
            </div>
            <div className="font-mono text-[11px] break-all text-muted-foreground">{endpoint.body}</div>
            <div className="text-[11px] text-muted-foreground">
              Backed by <code className="font-mono text-foreground">{endpoint.backedBy}</code>
            </div>
          </div>
        ))}
      </div>

      {endpointTemplate && (
        <Button
          size="sm"
          variant="secondary"
          onClick={() => addCodeCell(endpointTemplate.code, endpointTemplate.label)}
        >
          <Plus aria-hidden="true" />
          Insert mocked fetch cell
        </Button>
      )}
    </div>
  );
}

function FilesPanel({ notebook }: { notebook: NotebookId }) {
  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-col gap-1.5">
        <div className="text-[11px] font-semibold tracking-wide text-muted-foreground uppercase">Open notebooks</div>
        {notebookFiles.map((file) => {
          const isActive = file.id === notebook;
          const content = (
            <>
              <div className="min-w-0">
                <div className="truncate font-mono text-xs font-medium text-foreground">{file.filename}</div>
                <div className="text-xs text-muted-foreground">{file.label}</div>
              </div>
              {isActive && (
                <Badge variant="secondary" className="shrink-0 text-[10px]">
                  Active
                </Badge>
              )}
            </>
          );
          if (isActive) {
            return (
              <div
                key={file.id}
                aria-current="page"
                className="flex items-center justify-between gap-2 rounded-xl border border-primary/40 bg-primary/5 px-2.5 py-2"
              >
                {content}
              </div>
            );
          }
          return (
            <a
              key={file.id}
              href={file.href}
              className="flex items-center justify-between gap-2 rounded-xl border border-border bg-card px-2.5 py-2 transition-colors hover:bg-muted"
            >
              {content}
            </a>
          );
        })}
      </div>

      <div className="flex flex-col gap-1.5">
        <div className="text-[11px] font-semibold tracking-wide text-muted-foreground uppercase">
          Downloadable datasets
        </div>
        {datasetFiles.map((file) => (
          <a
            key={file.name}
            href={file.href}
            download={file.name}
            className="flex items-start justify-between gap-2 rounded-xl border border-border bg-card p-2.5 transition-colors hover:bg-muted"
          >
            <div className="min-w-0">
              <div className="font-mono text-xs font-medium text-foreground">{file.name}</div>
              <div className="text-xs text-muted-foreground">{file.description}</div>
            </div>
            <Download aria-hidden="true" className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
          </a>
        ))}
      </div>

      <div className="flex flex-col gap-1.5">
        <div className="text-[11px] font-semibold tracking-wide text-muted-foreground uppercase">
          Importable kernel modules
        </div>
        {kernelModules.map((mod) => {
          const importLine = `import { ${mod.exports.slice(0, 2).join(', ')} } from '${mod.name}';`;
          return (
            <div
              key={mod.name}
              className="flex items-center justify-between gap-2 rounded-lg bg-muted/50 px-2.5 py-1.5"
            >
              <div className="min-w-0">
                <div className="truncate font-mono text-xs font-medium text-primary">{mod.name}</div>
                <div className="truncate font-mono text-[11px] text-muted-foreground">{mod.exports.join(', ')}</div>
              </div>
              <CopyIconButton text={importLine} label={`Copy import from ${mod.name}`} />
            </div>
          );
        })}
      </div>
    </div>
  );
}

function DataPanel({ notebook, tokenizers }: NotebookRailProps) {
  const [filter, setFilter] = useState('');
  const filtered = useMemo(() => {
    const q = filter.trim().toLowerCase();
    if (!q) return tokenizers;
    return tokenizers.filter((row) => row.name.toLowerCase().includes(q));
  }, [tokenizers, filter]);

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-col gap-2">
        <div className="text-[11px] font-semibold tracking-wide text-muted-foreground uppercase">
          Shipped models ({filtered.length})
        </div>
        <Input
          type="search"
          value={filter}
          onChange={(event) => setFilter(event.target.value)}
          placeholder="Filter tokenizers..."
          aria-label="Filter tokenizers"
          className="h-8 text-xs"
        />
        <div className="overflow-hidden rounded-xl border border-border">
          <table className="w-full text-left font-mono text-[11px]">
            <thead className="bg-muted/70 text-muted-foreground">
              <tr>
                <th className="px-2.5 py-1.5 font-medium">Model</th>
                <th className="px-2 py-1.5 text-right font-medium">Size</th>
                <th className="px-2.5 py-1.5 text-right font-medium">MAPE</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-border bg-card">
              {filtered.map((row) => (
                <tr key={row.name}>
                  <td className="max-w-36 truncate px-2.5 py-1.5 text-foreground">{row.name}</td>
                  <td className="px-2 py-1.5 text-right text-muted-foreground">{row.bytes} B</td>
                  <td className="px-2.5 py-1.5 text-right text-primary">
                    {row.mapePercent == null ? '—' : `${row.mapePercent.toFixed(2)}%`}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>

      <div className="flex flex-col gap-1">
        <div className="text-[11px] font-semibold tracking-wide text-muted-foreground uppercase">
          Charts &amp; tables in notebook
        </div>
        {dataCellLinks[notebook].map((item) => (
          <button
            key={item.id}
            type="button"
            onClick={() => scrollToCell(item.id)}
            className="flex items-center justify-between gap-2 rounded-lg px-2.5 py-1.5 text-left text-xs text-muted-foreground transition-colors hover:bg-muted hover:text-foreground"
          >
            <span className="truncate">{item.label}</span>
            <Badge variant="outline" className="shrink-0 text-[10px]">
              {item.kind}
            </Badge>
          </button>
        ))}
      </div>
    </div>
  );
}

export type NotebookRailProps = {
  notebook: NotebookId;
  tokenizers: readonly TokenizerSummary[];
};

export function NotebookRail({ notebook, tokenizers }: NotebookRailProps) {
  const { state } = useNotebookWorkbench();
  const activeItem = railItems.find((item) => item.id === state.panel) ?? null;

  return (
    <TooltipProvider>
      <Notebook.Rail>
        {railItems.map((item) => {
          const Icon = item.icon;
          const isActive = state.panel === item.id;
          return (
            <Tooltip key={item.id}>
              <TooltipTrigger
                render={
                  <Notebook.RailButton
                    active={isActive}
                    aria-label={item.label}
                    aria-controls="notebook-side-panel"
                    onClick={() => togglePanel(item.id)}
                  />
                }
              >
                <Icon aria-hidden="true" />
              </TooltipTrigger>
              <TooltipContent side="right">{item.label}</TooltipContent>
            </Tooltip>
          );
        })}
      </Notebook.Rail>

      <Notebook.Panel
        id="notebook-side-panel"
        open={activeItem !== null}
        aria-label={activeItem?.label ?? 'Tool panel'}
      >
        {activeItem && (
          <>
            <Notebook.PanelHeader>
              <Notebook.PanelTitle>{activeItem.label}</Notebook.PanelTitle>
              <Notebook.PanelClose onClick={() => openPanel(null)} />
            </Notebook.PanelHeader>
            <Notebook.PanelBody>
              {activeItem.id === 'toc' && <TableOfContents />}
              {activeItem.id === 'find' && <FindInNotebook />}
              {activeItem.id === 'snippets' && <SnippetsPanel />}
              {activeItem.id === 'inspector' && <TokenInspectorPanel />}
              {activeItem.id === 'endpoints' && <MockedEndpointsPanel />}
              {activeItem.id === 'files' && <FilesPanel notebook={notebook} />}
              {activeItem.id === 'data' && <DataPanel notebook={notebook} tokenizers={tokenizers} />}
            </Notebook.PanelBody>
          </>
        )}
      </Notebook.Panel>
    </TooltipProvider>
  );
}
