import type { HighlightedHtml } from '@stopdividingbyfour/notebook-core';
import { codeText } from '@stopdividingbyfour/ui/lib/styles';
import { cn } from '@stopdividingbyfour/ui/lib/utils';
import type { ComponentProps } from 'react';

export type CodeBlockProps = Omit<ComponentProps<'div'>, 'children' | 'dangerouslySetInnerHTML'> & {
  html: HighlightedHtml;
};

export function CodeBlock({ html, className, ...props }: CodeBlockProps) {
  return (
    <div
      data-slot="code-block"
      className={cn('min-w-0 [&_pre]:overflow-x-auto [&_pre]:bg-transparent!', codeText, className)}
      dangerouslySetInnerHTML={{ __html: html }}
      {...props}
    />
  );
}
