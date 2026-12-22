import type { HighlightedHtml, Lang } from '@stopdividingbyfour/notebook-core';
import { createHighlighterCore, type ShikiTransformer, type ThemeRegistration } from 'shiki/core';
import { createJavaScriptRegexEngine } from 'shiki/engine/javascript';

const token = (scope: string[], variable: string, fontStyle?: string) => ({
  scope,
  settings: { foreground: `var(--${variable})`, fontStyle },
});

const theme: ThemeRegistration = {
  name: 'notebook',
  type: 'dark',
  fg: 'var(--foreground)',
  bg: 'transparent',
  settings: [
    token(['comment', 'punctuation.definition.comment'], 'muted-foreground', 'italic'),
    token(
      ['punctuation', 'meta.brace', 'keyword.operator', 'punctuation.accessor', 'punctuation.separator'],
      'muted-foreground',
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
      'primary',
    ),
    token(['string', 'punctuation.definition.string'], 'code-string'),
    token(['punctuation.definition.template-expression'], 'muted-foreground'),
    token(['constant', 'constant.numeric', 'constant.language', 'support.constant'], 'code-constant'),
    token(
      [
        'variable.other.property',
        'variable.other.object.property',
        'meta.object-literal.key',
        'support.type.property-name',
        'entity.other.attribute-name',
      ],
      'code-property',
    ),
    token(
      ['entity.name.function', 'support.function', 'meta.function-call.generic', 'entity.name.function.macro'],
      'code-function',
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
      'code-type',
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
      'code-special',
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

export type { HighlightedHtml } from '@stopdividingbyfour/notebook-core';

export async function highlight(
  code: string,
  lang: Lang,
  transformers: ShikiTransformer[] = [],
): Promise<HighlightedHtml> {
  return (await highlighter).codeToHtml(code, { lang, theme: theme.name!, transformers }) as HighlightedHtml;
}
