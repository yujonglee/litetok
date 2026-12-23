import type { Extension } from '@codemirror/state';
import { EditorView } from '@codemirror/view';
import { tags as t } from '@lezer/highlight';
import { codeText } from '@stopdividingbyfour/ui/lib/styles';
import { cn } from '@stopdividingbyfour/ui/lib/utils';
import { createTheme } from '@uiw/codemirror-themes';
import ReactCodeMirror from '@uiw/react-codemirror';
import { useMemo } from 'react';

const code = (name: string) => `var(--code-${name})`;

const theme = createTheme({
  theme: 'dark',
  settings: {
    background: 'transparent',
    foreground: 'var(--foreground)',
    caret: 'var(--primary)',
    selection: 'color-mix(in oklab, var(--primary) 30%, transparent)',
    selectionMatch: 'transparent',
    lineHighlight: 'color-mix(in oklab, var(--primary) 10%, transparent)',
    gutterBackground: 'transparent',
    gutterBorder: 'transparent',
  },
  styles: [
    { tag: t.comment, color: 'var(--muted-foreground)', fontStyle: 'italic' },
    { tag: [t.punctuation, t.separator, t.operator, t.derefOperator, t.bracket], color: 'var(--muted-foreground)' },
    {
      tag: [t.keyword, t.controlKeyword, t.operatorKeyword, t.definitionKeyword, t.moduleKeyword, t.modifier, t.self],
      color: 'var(--primary)',
    },
    { tag: [t.string, t.character, t.attributeValue], color: code('string') },
    { tag: [t.number, t.bool, t.null, t.atom, t.constant(t.variableName)], color: code('constant') },
    { tag: [t.propertyName, t.definition(t.propertyName), t.attributeName], color: code('property') },
    {
      tag: [
        t.function(t.variableName),
        t.function(t.propertyName),
        t.function(t.definition(t.variableName)),
        t.standard(t.function(t.variableName)),
        t.macroName,
      ],
      color: code('function'),
    },
    { tag: [t.typeName, t.className, t.namespace, t.standard(t.typeName)], color: code('type') },
    {
      tag: [t.escape, t.regexp, t.special(t.string), t.meta, t.annotation, t.processingInstruction],
      color: code('special'),
    },
  ],
});

const layout = EditorView.theme({
  '&.cm-focused': { outline: 'none' },
  '&:not(.cm-focused) .cm-activeLine': { backgroundColor: 'transparent' },
  '.cm-scroller': { fontFamily: 'inherit', fontSize: 'inherit', lineHeight: 'inherit' },
  '.cm-content': { padding: '0' },
  '.cm-line': { padding: '0' },
  // The base theme has fixed light and dark colors, but the page theme can change while an editor is open.
  '.cm-tooltip': {
    border: '1px solid var(--border)',
    borderRadius: 'var(--radius)',
    backgroundColor: 'var(--popover)',
    color: 'var(--foreground)',
  },
  '.cm-tooltip.cm-tooltip-autocomplete > ul': { borderRadius: 'inherit', fontFamily: 'inherit' },
  '.cm-tooltip-autocomplete ul li[aria-selected]': {
    backgroundColor: 'var(--primary)',
    color: 'var(--primary-foreground)',
  },
  '.cm-panels': { backgroundColor: 'var(--muted)', color: 'var(--foreground)' },
  '.cm-panels-top': { borderBottom: '1px solid var(--border)' },
  '.cm-panels-bottom': { borderTop: '1px solid var(--border)' },
  '.cm-button, .cm-textfield': {
    border: '1px solid var(--input)',
    borderRadius: 'calc(var(--radius) - 4px)',
    backgroundColor: 'var(--background)',
    backgroundImage: 'none',
  },
  '.cm-button:active': { backgroundColor: 'var(--muted)', backgroundImage: 'none' },
  '.cm-panels :is(button, input):focus-visible': { outline: '2px solid var(--ring)' },
  '.cm-searchMatch': { backgroundColor: 'color-mix(in oklab, var(--warning) 20%, transparent)' },
  '.cm-searchMatch-selected': { outline: '1px solid var(--warning)' },
});

const basicSetup = {
  lineNumbers: false,
  foldGutter: false,
  highlightActiveLine: true,
  highlightActiveLineGutter: false,
};

export type CodeMirrorProps = {
  value: string;
  language: Extension;
  label: string;
  autoFocus: boolean;
  onChange?: (value: string) => void;
  className?: string;
};

export function CodeMirror({ value, language, label, autoFocus, onChange, className }: CodeMirrorProps) {
  // A new extensions array reconfigures the editor, even for a single keystroke.
  const extensions = useMemo(
    () => [language, layout, EditorView.contentAttributes.of({ 'aria-label': label })],
    [language, label],
  );
  return (
    <ReactCodeMirror
      data-slot="code-editor"
      className={cn('min-w-0', codeText, className)}
      value={value}
      onChange={onChange}
      autoFocus={autoFocus}
      theme={theme}
      basicSetup={basicSetup}
      // Tab leaves the editor. Mod+] and Mod+[ still indent.
      indentWithTab={false}
      extensions={extensions}
    />
  );
}
