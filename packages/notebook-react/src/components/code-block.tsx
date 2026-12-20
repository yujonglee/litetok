import type { HighlightedHtml } from '@litetok/notebook-core';
import { cn } from '@litetok/ui/lib/utils';
import type { ComponentProps } from 'react';

export type CodeBlockProps = Omit<ComponentProps<'div'>, 'children' | 'dangerouslySetInnerHTML'> & {
  html: HighlightedHtml;
};

export function CodeBlock({ html, className, ...props }: CodeBlockProps) {
  return (
    <div
      data-slot="code-block"
      className={cn(
        'min-w-0 font-mono text-xs leading-5 sm:text-sm sm:leading-6 [&_pre]:overflow-x-auto [&_pre]:bg-transparent!',
        className,
      )}
      dangerouslySetInnerHTML={{ __html: html }}
      {...props}
    />
  );
}
