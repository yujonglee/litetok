import type { Lang } from '@litetok/notebook-core';
import { createHighlighterCore, type ThemeRegistration } from 'shiki/core';
import { createJavaScriptRegexEngine } from 'shiki/engine/javascript';

const token = (scope: string[], variable: string, fontStyle?: string) => ({
  scope,
  settings: { foreground: `var(--code-${variable})`, fontStyle },
});

const theme: ThemeRegistration = {
  name: 'notebook',
  type: 'dark',
  fg: 'var(--code-foreground)',
  bg: 'transparent',
  settings: [
    token(['comment', 'punctuation.definition.comment'], 'comment', 'italic'),
    token(['punctuation', 'meta.brace', 'keyword.operator'], 'punctuation'),
    token(['keyword', 'storage', 'storage.type', 'storage.modifier', 'keyword.operator.new'], 'keyword'),
    token(['string', 'punctuation.definition.string'], 'string'),
    token(['constant', 'constant.numeric', 'constant.language', 'support.constant'], 'constant'),
    token(['entity.name.function', 'support.function', 'meta.function-call.generic'], 'function'),
    token(['entity.name.type', 'entity.name.class', 'entity.name.namespace', 'support.class', 'support.type'], 'type'),
  ],
};

const highlighter = createHighlighterCore({
  themes: [theme],
  langs: [
    import('@shikijs/langs/typescript'),
    import('@shikijs/langs/python'),
    import('@shikijs/langs/rust'),
    import('@shikijs/langs/shellscript'),
  ],
  langAlias: { sh: 'shellscript' },
  engine: createJavaScriptRegexEngine(),
});

declare const highlighted: unique symbol;
export type HighlightedHtml = string & { readonly [highlighted]: true };

export async function highlight(code: string, lang: Lang): Promise<HighlightedHtml> {
  return (await highlighter).codeToHtml(code, { lang, theme: theme.name! }) as HighlightedHtml;
}
