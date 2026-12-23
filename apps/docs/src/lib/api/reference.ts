import { groups, type Language, type Reference, type ReferenceSymbol } from '@stopdividingbyfour/doc-typescript/schema';

export const languageNames: Record<Language, string> = {
  python: 'Python',
  typescript: 'JavaScript and TypeScript',
};
export const groupNames: Record<ReferenceSymbol['group'], string> = {
  classes: 'Classes',
  functions: 'Functions',
  types: 'Types',
};

export function introduction(language: Language, packageName: string) {
  const description = `Every public class, function and type of the ${packageName} package for ${languageNames[language]}.`;
  const registry = {
    python: `[PyPI](https://pypi.org/project/${packageName}/)`,
    typescript: `[npm](https://www.npmjs.com/package/${packageName})`,
  }[language];
  const paragraphs = [`${description} The package is on ${registry}.`];
  if (language === 'typescript') {
    paragraphs.push(
      `\`${packageName}\` and \`${packageName}/wasm\` load the WebAssembly build. ` +
        `\`${packageName}/node\` loads the native addon. All three have the API on this page.`,
    );
  }
  return { description, markdown: paragraphs.join('\n\n') };
}

/** Show each shared example once, at the first class or function that uses it. */
export function referenceSections<T extends Pick<ReferenceSymbol, 'group' | 'name'>>(
  symbols: T[],
  examples: Record<string, { api: string[] }> = {},
) {
  const remaining = new Map(Object.entries(examples));
  function withExamples(symbol: T) {
    const names: string[] = [];
    if (symbol.group === 'types') return { ...symbol, examples: names };
    for (const [key, { api }] of remaining) {
      if (api.some((name) => name === symbol.name || name.startsWith(`${symbol.name}.`))) {
        names.push(key);
        remaining.delete(key);
      }
    }
    return { ...symbol, examples: names };
  }
  return groups
    .map((group) => ({
      group,
      symbols: symbols.filter((symbol) => symbol.group === group).map(withExamples),
    }))
    .filter(({ symbols }) => symbols.length > 0);
}

/** The link of a name such as `TextTokenizer` or `TextTokenizer.prefix`, if it is public. */
export function linkTo({ language, symbols }: Reference, name: string): string | undefined {
  const [symbolName, memberName] = name.split('.');
  const symbol = symbols.find((item) => item.name === symbolName);
  if (!symbol) return;
  const member = symbol.members.find((item) => item.name === memberName);
  if (memberName && !member) throw new Error(`${languageNames[language]} reference has no ${name}`);
  return `/docs/${language}/#${name}`;
}

/** Links the inline code of rendered docs that names a public symbol. */
export function linkCode(html: string, reference: Reference, current: string) {
  return html.replace(/<code>(\w+(?:\.\w+)?)(?:\(\))?<\/code>/g, (code, name: string) => {
    const href = name === current ? undefined : linkTo(reference, name);
    return href ? `<a href="${href}">${code}</a>` : code;
  });
}
