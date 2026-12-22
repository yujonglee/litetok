import type { Language, Reference, ReferenceSymbol } from '@stopdividingbyfour/doc-typescript/schema';

export const languageNames: Record<Language, string> = {
  python: 'Python',
  typescript: 'JavaScript and TypeScript',
};
export const groupNames: Record<ReferenceSymbol['group'], string> = {
  classes: 'Classes',
  functions: 'Functions',
  types: 'Types',
};

export type Link = { label: string; href: string };

// The first letter keeps its case, which tells `imageDimensions` from `ImageDimensions`.
const key = (name: string) => name.slice(0, 1) + name.slice(1).replaceAll('_', '').toLowerCase();

const linkOf = (language: Language, name: string): Link => ({ label: name, href: `/api/${language}/#${name}` });

/** The link of a name such as `TextTokenizer` or `TextTokenizer.prefix`, if it is public. */
export function linkTo({ language, symbols }: Reference, name: string): Link | undefined {
  const [symbolName, memberName] = name.split('.');
  const symbol = symbols.find((item) => item.name === symbolName);
  if (!symbol) return;
  const member = symbol.members.find((item) => item.name === memberName);
  if (memberName && !member) throw new Error(`${languageNames[language]} reference has no ${name}`);
  return linkOf(language, name);
}

/** The same symbol or member in another language, where names differ only in case and underscores. */
export function counterpart(other: Reference, name: string): Link | undefined {
  const [symbolName = '', memberName] = name.split('.');
  const symbol = other.symbols.find((item) => key(item.name) === key(symbolName));
  if (!symbol) return;
  if (!memberName) return linkOf(other.language, symbol.name);
  const member = symbol.members.find((item) => key(item.name) === key(memberName));
  return member && linkOf(other.language, `${symbol.name}.${member.name}`);
}

/** Links the inline code of rendered docs that names a public symbol. */
export function linkCode(html: string, reference: Reference, current: string) {
  return html.replace(/<code>(\w+(?:\.\w+)?)(?:\(\))?<\/code>/g, (code, name: string) => {
    const link = name === current ? undefined : linkTo(reference, name);
    return link ? `<a href="${link.href}">${code}</a>` : code;
  });
}
