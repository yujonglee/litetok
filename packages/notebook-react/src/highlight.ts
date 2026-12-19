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
    token(
      ['punctuation', 'meta.brace', 'keyword.operator', 'punctuation.accessor', 'punctuation.separator'],
      'punctuation',
    ),
    token(
      [
        'keyword',
        'keyword.control',
        'keyword.operator.new',
        'keyword.operator.expression',
        'keyword.operator.logical.python',
        'keyword.operator.wordlike',
        'storage',
        'storage.type',
        'storage.modifier',
        'variable.language.this',
        'variable.language.self',
        'variable.language.super',
      ],
      'keyword',
    ),
    token(['string', 'punctuation.definition.string'], 'string'),
    token(['punctuation.definition.template-expression'], 'punctuation'),
    token(['constant', 'constant.numeric', 'constant.language', 'support.constant'], 'constant'),
    token(
      [
        'variable.other.property',
        'variable.other.object.property',
        'meta.object-literal.key',
        'support.type.property-name',
        'entity.other.attribute-name',
      ],
      'property',
    ),
    token(
      ['entity.name.function', 'support.function', 'meta.function-call.generic', 'entity.name.function.macro'],
      'function',
    ),
    token(
      [
        'entity.name.type',
        'entity.name.class',
        'entity.name.namespace',
        'entity.name.module',
        'support.class',
        'support.type',
        'support.type.primitive',
      ],
      'type',
    ),
    token(
      [
        'constant.character.escape',
        'string.regexp',
        'meta.decorator',
        'meta.attribute',
        'punctuation.definition.decorator',
        'entity.name.tag',
        'variable.parameter.option',
      ],
      'special',
    ),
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
