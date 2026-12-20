import {
  parse,
  type ImportDeclaration,
  type ImportDefaultSpecifier,
  type ImportSpecifier,
  type ModuleDeclaration,
  type Statement,
} from 'acorn';
import type { AnyDisplayCatalog } from './catalog.ts';
import { builtinCatalog, notebook } from './display.ts';
import { fmt } from './format.ts';
import type { Kernel, Output } from './kernel.ts';

export type Module = Readonly<Record<string, unknown>>;
export type Modules = Readonly<Record<string, Module>>;

export interface KernelOptions {
  readonly modules?: Modules;
  readonly fetch?: typeof globalThis.fetch;
  readonly notebook?: Module;
  readonly catalog?: AnyDisplayCatalog;
}

const AsyncFunction = (async () => {}).constructor as new (
  ...params: string[]
) => (...args: unknown[]) => Promise<unknown>;

function format(value: unknown): string {
  if (typeof value === 'string') return JSON.stringify(value);
  if (typeof value === 'function') return `[Function: ${value.name || 'anonymous'}]`;
  if (typeof value !== 'object' || value === null) return String(value);
  if (Array.isArray(value)) return `[${value.map(format).join(', ')}]`;
  if (value.toString !== Object.prototype.toString) return String(value);
  return JSON.stringify(value) ?? String(value);
}

function exportName(specifier: ImportSpecifier | ImportDefaultSpecifier): string {
  if (specifier.type === 'ImportDefaultSpecifier') return 'default';
  return specifier.imported.type === 'Identifier' ? specifier.imported.name : String(specifier.imported.value);
}

function bindings(node: ImportDeclaration, modules: Modules): readonly string[] {
  const from = String(node.source.value);
  const exports = modules[from];
  if (!exports) {
    const allowed = Object.keys(modules)
      .map((name) => `'${name}'`)
      .join(', ');
    throw new SyntaxError(`only ${allowed} can be imported here, not '${from}'`);
  }
  const module = `__modules[${JSON.stringify(from)}]`;
  return node.specifiers.map((specifier) => {
    if (specifier.type === 'ImportNamespaceSpecifier') return `const ${specifier.local.name} = ${module};`;
    const name = exportName(specifier);
    if (!Object.hasOwn(exports, name)) {
      throw new SyntaxError(
        name === 'default' ? `'${from}' has no default export` : `'${from}' does not export '${name}'`,
      );
    }
    return `const ${specifier.local.name} = ${module}[${JSON.stringify(name)}];`;
  });
}

function rewrite(source: string, node: Statement | ModuleDeclaration, last: boolean): string {
  if (node.type === 'ImportDeclaration') return '';
  if (last && node.type === 'ExpressionStatement')
    return `return (${source.slice(node.expression.start, node.expression.end)});`;
  return source.slice(node.start, node.end);
}

// Turns module code into an async function body: imports read from `__modules`, and a trailing
// expression is returned so it shows as the cell's result, as in a notebook.
function compile(source: string, modules: Modules): string {
  const { body } = parse(source, { ecmaVersion: 'latest', sourceType: 'module' });
  const imports = body.filter((node) => node.type === 'ImportDeclaration').flatMap((node) => bindings(node, modules));
  const statements = body.map((node, index) => rewrite(source, node, index === body.length - 1));
  return [...imports, ...statements].join('\n');
}

// A display in the active catalog, or a list of them, is shown as declared. Any other value shows as text.
function results(value: unknown, catalog: AnyDisplayCatalog): readonly Output[] {
  if (value === undefined) return [];
  if (catalog.is(value)) return [{ kind: 'display', display: value }];
  if (Array.isArray(value) && value.length > 0 && value.every((item) => catalog.is(item)))
    return value.map((display) => ({ kind: 'display', display }));
  return [{ kind: 'result', text: format(value) }];
}

async function run(source: string, modules: Modules, catalog: AnyDisplayCatalog): Promise<readonly Output[]> {
  const lines: Output[] = [];
  const print =
    (kind: 'log' | 'error') =>
    (...values: unknown[]) => {
      lines.push({ kind, text: values.map((value) => (typeof value === 'string' ? value : format(value))).join(' ') });
    };
  const console = {
    log: print('log'),
    info: print('log'),
    debug: print('log'),
    warn: print('error'),
    error: print('error'),
  };
  const display = (...items: unknown[]): void => {
    for (const item of items) {
      lines.push(...results(item, catalog));
    }
  };
  const output = {
    clear: (): void => {
      lines.length = 0;
    },
  };
  const runModules: Modules = {
    ...modules,
    notebook: {
      display,
      output,
      ...modules.notebook,
    },
  };
  try {
    const value = await new AsyncFunction('__modules', 'console', compile(source, runModules))(runModules, console);
    return [...lines, ...results(value, catalog)];
  } catch (error) {
    return [
      ...lines,
      { kind: 'error', text: error instanceof Error ? `${error.name}: ${error.message}` : format(error) },
    ];
  }
}

function createPostJson(fetchFn: typeof globalThis.fetch) {
  return async (url: string | URL, body: unknown): Promise<unknown> => {
    const response = await fetchFn(url, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify(body),
    });
    return response.json();
  };
}

function isKernelOptions(value: Modules | KernelOptions): value is KernelOptions {
  const keys = Object.keys(value);
  if (keys.length === 0) return false;
  if (!keys.every((key) => key === 'modules' || key === 'fetch' || key === 'notebook' || key === 'catalog')) {
    return false;
  }
  if ('fetch' in value && value.fetch !== undefined && typeof value.fetch !== 'function') return false;
  return true;
}

// Runs JavaScript cells that may import only 'notebook' and the modules given here, keyed by
// import specifier. With `fetch`, 'notebook' also exports `fetch` and `postJson`, so cells call
// the consumer's router and never the network.
export function javascriptKernel(options: KernelOptions): Kernel;
export function javascriptKernel(modules: Modules, fetch?: typeof globalThis.fetch): Kernel;
export function javascriptKernel(
  modulesOrOptions: Modules | KernelOptions,
  legacyFetch?: typeof globalThis.fetch,
): Kernel {
  const options: KernelOptions =
    legacyFetch !== undefined
      ? { modules: modulesOrOptions as Modules, fetch: legacyFetch }
      : isKernelOptions(modulesOrOptions)
        ? modulesOrOptions
        : { modules: modulesOrOptions };
  const fetchFn = options.fetch;
  const catalog = options.catalog ?? builtinCatalog;
  const builtinNotebook: Module = {
    ...notebook,
    fmt,
    ...(fetchFn ? { fetch: fetchFn, postJson: createPostJson(fetchFn) } : {}),
    ...options.notebook,
  };
  const available: Modules = {
    ...options.modules,
    notebook: builtinNotebook,
  };
  return (source) => run(source, available, catalog);
}
