import { readdir, readFile } from 'node:fs/promises';
import { basename } from 'node:path';
import { fileURLToPath } from 'node:url';
import { highlight } from '@stopdividingbyfour/notebook-markdown/highlight';
import { createExamples } from '@stopdividingbyfour/doc-typescript/examples';
import { type Language, type Reference, referenceSchema } from '@stopdividingbyfour/doc-typescript/schema';
import { markdownToHtml } from 'satteri';
import type { Plugin } from 'vite';
import type { ApiDocs, ApiExample, ApiSymbol } from '../../src/data/api.ts';
import { groupNames, introduction, languageNames, linkCode, referenceSections } from '../../src/lib/api/reference.ts';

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

type SourceExample = { api: string[]; code: string };

function renderMarkdown(reference: Reference, intro: string, examples: Record<string, SourceExample> = {}) {
  const { language } = reference;
  const fence = (code: string) => `\`\`\`${language}\n${code}\n\`\`\``;
  const blocks = [`# ${languageNames[language]} API`, intro];
  for (const { group, symbols } of referenceSections(reference.symbols, examples)) {
    blocks.push(`## ${groupNames[group]}`);
    for (const symbol of symbols) {
      blocks.push(`### ${symbol.name}`, fence(symbol.signature), symbol.doc);
      for (const member of symbol.members) {
        blocks.push(`#### ${symbol.name}.${member.name}`, fence(member.signature));
        if (member.doc) blocks.push(member.doc);
      }
      for (const key of symbol.examples) {
        blocks.push(`#### Example: ${key}`, fence(examples[key]!.code));
      }
    }
  }
  return blocks.join('\n\n') + '\n';
}

async function renderReference(reference: Reference): Promise<ApiSymbol[]> {
  const lang = reference.language === 'python' ? 'python' : 'ts';
  const renderDoc = (doc: string, page: string) => linkCode(markdownToHtml(doc).html, reference, page);
  return Promise.all(
    reference.symbols.map(async (symbol) => ({
      ...symbol,
      signature: await highlight(symbol.signature, lang),
      doc: renderDoc(symbol.doc, symbol.name),
      members: await Promise.all(
        symbol.members.map(async (member) => ({
          ...member,
          signature: await highlight(member.signature, lang),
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
  const { variants, api } = await example(`${name}.ts`, code);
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
      const sources: Record<string, SourceExample> = {};
      for (const name of (await readdir(examplesDir)).toSorted()) {
        const file = examplesDir + name;
        this.addWatchFile(file);
        const key = basename(name, '.ts');
        const code = (await readFile(file, 'utf8')).trimEnd();
        examples[key] = await renderExample(key, code, example);
        sources[key] = { api: examples[key].api, code };
      }
      const py = introduction('python', python.package);
      const ts = introduction('typescript', typescript.package);
      const docs: ApiDocs = {
        introductions: {
          python: { description: py.description, html: markdownToHtml(py.markdown).html },
          typescript: { description: ts.description, html: markdownToHtml(ts.markdown).html },
        },
        markdown: {
          python: renderMarkdown(python, py.markdown),
          typescript: renderMarkdown(typescript, ts.markdown, sources),
        },
        references: {
          python: await renderReference(python),
          typescript: await renderReference(typescript),
        },
        examples,
      };
      return `export default ${JSON.stringify(docs)}`;
    },
  };
}
