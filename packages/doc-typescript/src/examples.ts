import { stripTypeScriptTypes } from 'node:module';
import { resolve } from 'node:path';
import { createTransformerFactory, rendererRich } from '@shikijs/twoslash/core';
import { format } from 'oxfmt';
import type { ShikiTransformer } from 'shiki';
import { createTwoslasher, type TwoslashReturn } from 'twoslash';
import ts from 'typescript';
import type { Reference } from './schema.ts';

export const syntaxes = ['ts', 'js'] as const;
export const runtimes = ['wasm', 'node'] as const;
export type Syntax = (typeof syntaxes)[number];
export type Runtime = (typeof runtimes)[number];

export type ExampleVariant = {
  syntax: Syntax;
  runtime: Runtime;
  code: string;
  /** Adds the type hovers when the code is highlighted. */
  transformer: ShikiTransformer;
};

export type Example = {
  variants: ExampleVariant[];
  /** The public API the example uses, such as `TextTokenizer.countEstimate`. */
  api: string[];
};

const style = { singleQuote: true, printWidth: 80 };

async function formatted(name: string, code: string) {
  const result = await format(name, code, style);
  if (result.errors.length > 0) throw new Error(`cannot format ${name}: ${result.errors[0]?.message}`);
  return result.code.trimEnd();
}

/** The public names in the hovers of an example. */
function usedApi(nodes: TwoslashReturn, { symbols }: Reference) {
  const used = new Set<string>();
  for (const { text } of nodes.hovers) {
    const [, name = '', member] =
      /^(?:\((?:alias|method|property|getter|accessor)\) )?(?:class |function |interface |constructor |const |new )?(\w+)(?:\.(\w+))?/.exec(
        text,
      ) ?? [];
    const symbol = symbols.find((item) => item.name === name);
    if (!symbol) continue;
    if (!member) used.add(name);
    else if (symbol.members.some((item) => item.name === member)) used.add(`${name}.${member}`);
  }
  return [...used];
}

/**
 * Prepares TypeScript examples that import from `packageName`. Each is checked in both syntaxes
 * against every entry point, and a type error throws. `root` is a directory that can import it.
 */
export function createExamples(root: string, reference: Reference) {
  const twoslasher = createTwoslasher({
    // Twoslash reports no type errors at all when this ends with a slash.
    vfsRoot: resolve(root),
    compilerOptions: {
      target: ts.ScriptTarget.ES2023,
      module: ts.ModuleKind.ESNext,
      moduleResolution: ts.ModuleResolutionKind.Bundler,
      lib: ['lib.es2023.d.ts', 'lib.dom.d.ts', 'lib.dom.iterable.d.ts'],
      types: [],
      strict: true,
      noUncheckedIndexedAccess: true,
      allowJs: true,
      checkJs: true,
    },
  });
  const packageName = reference.package;
  const importOf = (entry: string) => `from '${packageName}${entry}';`;

  function check(name: string, code: string, syntax: Syntax) {
    try {
      // JavaScript has nowhere to write a parameter's type.
      return twoslasher(code, syntax, { compilerOptions: { noImplicitAny: syntax === 'ts' } });
    } catch (error) {
      const { recommendation, message } = error as Error & { recommendation?: string };
      throw new Error(`${name} has type errors as ${syntax}:\n${recommendation ?? message}`, { cause: error });
    }
  }

  return async function example(name: string, source: string): Promise<Example> {
    if (source.split(importOf('')).length !== 2) throw new Error(`${name} must import once ${importOf('')}`);
    const variants: ExampleVariant[] = [];
    let api: string[] = [];
    for (const syntax of syntaxes) {
      const code = await formatted(
        `example.${syntax}`,
        syntax === 'ts' ? source : stripTypeScriptTypes(source, { mode: 'strip' }),
      );
      check(name, code.replace(importOf(''), importOf('/wasm')), syntax);
      for (const runtime of runtimes) {
        const shown = code.replace(
          importOf(''),
          runtime === 'node' ? importOf('/node') : `${importOf('')} // or '${packageName}/wasm'`,
        );
        const nodes = check(name, shown, syntax);
        if (syntax === 'ts') api = usedApi(nodes, reference);
        // The highlighter reads the language from here, and has one grammar for both syntaxes.
        const highlighted = { ...nodes, meta: { ...nodes.meta, extension: 'ts' } };
        const transformer = createTransformerFactory(
          () => highlighted,
          rendererRich(),
        )({
          langs: ['ts'],
        });
        variants.push({ syntax, runtime, code: shown, transformer });
      }
    }
    return { variants, api };
  };
}
