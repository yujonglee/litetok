import { readdir, readFile } from 'node:fs/promises';
import { basename } from 'node:path';
import { fileURLToPath } from 'node:url';
import { highlight } from '@stopdividingbyfour/notebook-markdown/highlight';
import { createExamples } from '@stopdividingbyfour/doc-typescript/examples';
import { languages, referenceSchema } from '@stopdividingbyfour/doc-typescript/schema';
import { markdownToHtml } from 'satteri';
import { counterpart, linkCode } from '../src/lib/api/reference.ts';

const suffix = '?api';
const root = fileURLToPath(new URL('..', import.meta.url));
const examplesDir = fileURLToPath(new URL('../src/examples/', import.meta.url));

async function readReference(language) {
  const file = fileURLToPath(import.meta.resolve(`@stopdividingbyfour/doc-${language}/reference.json`));
  const parsed = referenceSchema.safeParse(JSON.parse(await readFile(file, 'utf8')));
  if (!parsed.success || parsed.data.language !== language) {
    throw new Error(`${file} is not a ${language} reference: ${parsed.error?.message ?? 'wrong language'}`);
  }
  return { file, reference: parsed.data };
}

async function renderReference(reference, other) {
  const lang = reference.language === 'python' ? 'python' : 'ts';
  const render = async (item, name, page) => ({
    signature: await highlight(item.signature, lang),
    doc: item.doc && linkCode(markdownToHtml(item.doc).html, reference, page),
    counterpart: counterpart(other, name),
  });
  return Promise.all(
    reference.symbols.map(async (symbol) => ({
      ...symbol,
      ...(await render(symbol, symbol.name, symbol.name)),
      members: await Promise.all(
        symbol.members.map(async (member) => ({
          ...member,
          ...(await render(member, `${symbol.name}.${member.name}`, symbol.name)),
        })),
      ),
    })),
  );
}

async function renderExample(name, code, example) {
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
export function apiDocs() {
  return {
    name: 'api-docs',
    enforce: 'pre',
    async load(id) {
      if (!id.endsWith('data/api.ts' + suffix)) return;
      const sources = Object.fromEntries(
        await Promise.all(languages.map(async (language) => [language, await readReference(language)])),
      );
      const { python, typescript } = Object.fromEntries(
        Object.entries(sources).map(([language, { reference }]) => [language, reference]),
      );
      for (const { file } of Object.values(sources)) this.addWatchFile(file);

      const example = createExamples(root, typescript);
      const examples = {};
      for (const name of (await readdir(examplesDir)).toSorted()) {
        const file = examplesDir + name;
        this.addWatchFile(file);
        const key = basename(name, '.ts');
        examples[key] = await renderExample(key, await readFile(file, 'utf8'), example);
      }
      const references = {
        python: await renderReference(python, typescript),
        typescript: await renderReference(typescript, python),
      };
      return `export default ${JSON.stringify({ references, examples })}`;
    },
  };
}
