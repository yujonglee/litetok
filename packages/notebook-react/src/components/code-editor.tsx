import type { Extension } from '@codemirror/state';
import type { HighlightedHtml, Lang } from '@stopdividingbyfour/notebook-core';
import { codeText, focusRing } from '@stopdividingbyfour/ui/lib/styles';
import { cn } from '@stopdividingbyfour/ui/lib/utils';
import { lazy, startTransition, Suspense, useState } from 'react';
import { CodeBlock } from './code-block.tsx';
import type { CodeMirrorProps } from './code-mirror.tsx';

const editor = (language: () => Promise<Extension>) =>
  lazy(async () => {
    const [{ CodeMirror }, extension] = await Promise.all([import('./code-mirror.tsx'), language()]);
    return { default: (props: Omit<CodeMirrorProps, 'language'>) => <CodeMirror {...props} language={extension} /> };
  });

const editors = {
  ts: editor(() => import('@codemirror/lang-javascript').then((module) => module.javascript({ typescript: true }))),
  python: editor(() => import('@codemirror/lang-python').then((module) => module.python())),
  rust: editor(() => import('@codemirror/lang-rust').then((module) => module.rust())),
  sh: editor(() =>
    Promise.all([import('@codemirror/language'), import('@codemirror/legacy-modes/mode/shell')]).then(
      ([language, mode]) => language.StreamLanguage.define(mode.shell),
    ),
  ),
} satisfies Record<Lang, unknown>;

export type CodeEditorProps = {
  value: string;
  lang: Lang;
  label: string;
  fallback?: HighlightedHtml;
  onChange?: (value: string) => void;
  className?: string;
};

// Shows the build-time highlighted code until the reader points at it or focuses it. The editor
// then downloads inside a transition, so the code stays on screen until the editor replaces it.
export function CodeEditor({ fallback, lang, className, ...editor }: CodeEditorProps) {
  const [intent, setIntent] = useState<'none' | 'pointer' | 'focus'>(fallback ? 'none' : 'focus');
  const Editor = editors[lang];
  const code = fallback ? (
    <CodeBlock
      data-slot="code-editor"
      tabIndex={0}
      aria-label={editor.label}
      html={fallback}
      className={cn('min-w-0 cursor-text [content-visibility:auto]', focusRing, className)}
      style={{ containIntrinsicBlockSize: `auto ${editor.value.split('\n').length}lh` }}
      onPointerEnter={() => startTransition(() => setIntent((current) => (current === 'none' ? 'pointer' : current)))}
      onFocus={() => startTransition(() => setIntent('focus'))}
      onBlur={() => startTransition(() => setIntent('pointer'))}
    />
  ) : (
    <pre
      data-slot="code-editor"
      tabIndex={0}
      aria-label={editor.label}
      className={cn('min-w-0 cursor-text overflow-x-auto text-foreground', codeText, focusRing, className)}
    >
      <code>{editor.value}</code>
    </pre>
  );

  return (
    <Suspense fallback={code}>
      {intent === 'none' ? code : <Editor {...editor} autoFocus={intent === 'focus'} className={className} />}
    </Suspense>
  );
}
