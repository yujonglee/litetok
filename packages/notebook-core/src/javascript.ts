import {
  parse,
  type ImportDeclaration,
  type ImportDefaultSpecifier,
  type ImportSpecifier,
  type ModuleDeclaration,
  type Statement,
} from 'acorn';
import { isDisplay, notebook } from './display.ts';
import type { Kernel, Output } from './kernel.ts';

export type Module = Readonly<Record<string, unknown>>;
export type Modules = Readonly<Record<string, Module>>;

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

// A display, or a list of them, is shown as declared. Any other value shows as text.
function results(value: unknown): readonly Output[] {
  if (value === undefined) return [];
  if (isDisplay(value)) return [{ kind: 'display', display: value }];
  if (Array.isArray(value) && value.length > 0 && value.every(isDisplay))
    return value.map((display) => ({ kind: 'display', display }));
  return [{ kind: 'result', text: format(value) }];
}

async function run(source: string, modules: Modules): Promise<readonly Output[]> {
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
  try {
    const value = await new AsyncFunction('__modules', 'console', compile(source, modules))(modules, console);
    return [...lines, ...results(value)];
  } catch (error) {
    return [
      ...lines,
      { kind: 'error', text: error instanceof Error ? `${error.name}: ${error.message}` : format(error) },
    ];
  }
}

// Runs JavaScript cells that may import only 'notebook' and the modules given here, keyed by
// import specifier. With `fetch`, 'notebook' also exports it, so cells call it and not the network.
export function javascriptKernel(modules: Modules, fetch?: typeof globalThis.fetch): Kernel {
  const available = { notebook: fetch ? { ...notebook, fetch } : notebook, ...modules };
  return (source) => run(source, available);
}
