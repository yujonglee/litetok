import { readdir, readFile } from 'node:fs/promises';
import { basename } from 'node:path';
import { fileURLToPath } from 'node:url';
import { highlight } from '@stopdividingbyfour/notebook-markdown/highlight';
import { createExamples } from '@stopdividingbyfour/doc-typescript/examples';
import { type Language, type Reference, referenceSchema } from '@stopdividingbyfour/doc-typescript/schema';
import { markdownToHtml } from 'satteri';
import type { Plugin } from 'vite';
import type { ApiDocs, ApiExample, ApiSymbol } from '../../src/data/api.ts';
import { counterpart, linkCode } from '../../src/lib/api/reference.ts';

const suffix = '?api';
const root = fileURLToPath(new URL('../..', import.meta.url));
const examplesDir = fileURLToPath(new URL('../../src/examples/', import.meta.url));

async function readReference(language: Language) {
  const file = fileURLToPath(import.meta.resolve(`@stopdividingbyfour/doc-${language}/reference.json`));
  const parsed = referenceSchema.safeParse(JSON.parse(await readFile(file, 'utf8')));
  if (!parsed.success || parsed.data.language !== language) {
    throw new Error(`${file} is not a ${language} reference: ${parsed.error?.message ?? 'wrong language'}`);
  }
  return { file, reference: parsed.data };
}

async function renderReference(reference: Reference, other: Reference): Promise<ApiSymbol[]> {
  const lang = reference.language === 'python' ? 'python' : 'ts';
  const renderDoc = (doc: string, page: string) => linkCode(markdownToHtml(doc).html, reference, page);
  const render = async (signature: string, name: string) => ({
    signature: await highlight(signature, lang),
    counterpart: counterpart(other, name),
  });
  return Promise.all(
    reference.symbols.map(async (symbol) => ({
      ...symbol,
      ...(await render(symbol.signature, symbol.name)),
      doc: renderDoc(symbol.doc, symbol.name),
      members: await Promise.all(
        symbol.members.map(async (member) => ({
          ...member,
          ...(await render(member.signature, `${symbol.name}.${member.name}`)),
          doc: member.doc && renderDoc(member.doc, symbol.name),
        })),
      ),
    })),
  );
}

async function renderExample(
  name: string,
  code: string,
  example: ReturnType<typeof createExamples>,
): Promise<ApiExample> {
  const { variants, api } = await example(`${name}.ts`, code.trimEnd());
  return {
    api,
    javascript: await Promise.all(
      variants.map(async ({ syntax, runtime, code, transformer }) => ({
        syntax,
        runtime,
        html: await highlight(code, 'ts', [transformer]),
      })),
    ),
  };
}

/** Joins the generated references with the type-checked examples. */
export function apiDocs(): Plugin {
  return {
    name: 'api-docs',
    enforce: 'pre',
    async load(id) {
      if (!id.endsWith('data/api.ts' + suffix)) return;
      const [{ file: pythonFile, reference: python }, { file: typescriptFile, reference: typescript }] =
        await Promise.all([readReference('python'), readReference('typescript')]);
      this.addWatchFile(pythonFile);
      this.addWatchFile(typescriptFile);

      const example = createExamples(root, typescript);
      const examples: ApiDocs['examples'] = {};
      for (const name of (await readdir(examplesDir)).toSorted()) {
        const file = examplesDir + name;
        this.addWatchFile(file);
        const key = basename(name, '.ts');
        examples[key] = await renderExample(key, await readFile(file, 'utf8'), example);
      }
      const docs: ApiDocs = {
        references: {
          python: await renderReference(python, typescript),
          typescript: await renderReference(typescript, python),
        },
        examples,
      };
      return `export default ${JSON.stringify(docs)}`;
    },
  };
}
