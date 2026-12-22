import { readdir, readFile } from 'node:fs/promises';
import { basename } from 'node:path';
import { fileURLToPath } from 'node:url';
import { highlight } from '@stopdividingbyfour/notebook-markdown/highlight';
import { createExamples } from '@stopdividingbyfour/doc-typescript/examples';
import { languages, referenceSchema } from '@stopdividingbyfour/doc-typescript/schema';
import { parseFrontmatter } from 'astro/markdown';
import { markdownToHtml } from 'satteri';
import { guideHref } from '../src/lib/api/guides.ts';
import { counterpart, linkCode, linkTo } from '../src/lib/api/reference.ts';

const suffix = '?api';
const root = fileURLToPath(new URL('..', import.meta.url));
const guides = fileURLToPath(new URL('../src/guides/', import.meta.url));
const rustExamples = fileURLToPath(new URL('../../../crates/stopdividingbyfour/examples/', import.meta.url));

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

/** Which guide shows each example. */
async function readGuides() {
  const files = [];
  const shownBy = new Map();
  for (const name of (await readdir(guides)).filter((file) => file.endsWith('.mdx'))) {
    files.push(guides + name);
    const { content, frontmatter } = parseFrontmatter(await readFile(guides + name, 'utf8'));
    for (const [, example] of content.matchAll(/<Example\s+name="([^"]+)"/g)) {
      if (shownBy.has(example)) throw new Error(`Two guides show the example ${example}`);
      shownBy.set(example, { label: frontmatter.title, href: guideHref(basename(name, '.mdx')) });
    }
  }
  return { files, shownBy };
}

async function renderExample(name, guide, example, { typescript, python }) {
  const read = (path) => readFile(path, 'utf8').then((code) => code.trimEnd());
  const files = [`${guides}examples/${name}.ts`, `${guides}examples/${name}.py`, `${rustExamples}${name}.rs`];
  const [tsCode, pythonCode, rustCode] = await Promise.all(files.map(read));
  const { variants, api } = await example(`${name}.ts`, tsCode);

  const inPython = (link) => new RegExp(`\\b${link.label.split('.').at(-1)}\\b`).test(pythonCode);
  return {
    files,
    guide,
    javascript: await Promise.all(
      variants.map(async ({ syntax, runtime, code, transformer }) => ({
        syntax,
        runtime,
        html: await highlight(code, 'ts', [transformer]),
      })),
    ),
    python: await highlight(pythonCode, 'python'),
    rust: await highlight(rustCode, 'rust'),
    api: {
      typescript: api.map((item) => linkTo(typescript, item)),
      python: api
        .map((item) => counterpart(python, item))
        .filter((link) => link && (inPython(link) || !link.label.includes('.'))),
    },
  };
}

/** Joins the generated references with the guides and their type-checked examples. */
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
      const { files, shownBy } = await readGuides();
      for (const file of [...files, ...Object.values(sources).map((source) => source.file)]) this.addWatchFile(file);

      const written = (await readdir(`${guides}examples`)).map((file) => file.replace(/\.\w+$/, ''));
      const unused = written.find((name) => !shownBy.has(name));
      if (unused) throw new Error(`No guide shows the example ${unused}`);

      const example = createExamples(root, typescript);
      const examples = {};
      for (const [name, guide] of shownBy) {
        const { files: read, ...rendered } = await renderExample(name, guide, example, { typescript, python });
        for (const file of read) this.addWatchFile(file);
        examples[name] = rendered;
      }
      const references = {
        python: await renderReference(python, typescript),
        typescript: await renderReference(typescript, python),
      };
      return `export default ${JSON.stringify({ references, examples })}`;
    },
  };
}
