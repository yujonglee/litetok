import type { Output } from '@stopdividingbyfour/notebook-core';
import { MotionProvider } from '@stopdividingbyfour/ui/lib/motion';
import { cn, cva } from '@stopdividingbyfour/ui/lib/utils';
import * as m from 'motion/react-m';
import { dequal } from 'dequal/lite';
import { memo, type ComponentProps } from 'react';
import { DisplayRenderer, type AnyDisplayRegistry } from './registry.tsx';

export const outputLineVariants = cva('whitespace-pre-wrap', {
  variants: {
    kind: {
      result: 'text-foreground',
      log: 'text-muted-foreground',
      error: 'text-destructive',
    },
  },
  defaultVariants: {
    kind: 'result',
  },
});

/** An output and the revision that last changed it, which is its identity across runs. */
export type OutputEntry = { readonly output: Output; readonly since: number };

export const freshOutputs = (outputs: readonly Output[], since: number): readonly OutputEntry[] =>
  outputs.map((output) => ({ output, since }));

/** Keeps the previous entry wherever a run produced an equal output in the same position. */
export const reconcileOutputs = (
  previous: readonly OutputEntry[],
  outputs: readonly Output[],
  since: number,
): readonly OutputEntry[] =>
  outputs.map((output, index) => {
    const entry = previous[index];
    return entry && dequal(entry.output, output) ? entry : { output, since };
  });

export type OutputsProps = Omit<ComponentProps<'div'>, 'children'> & {
  outputs: readonly OutputEntry[];
  revision?: number;
  registry?: AnyDisplayRegistry;
};

const DisplayOutput = memo(DisplayRenderer);

export const Outputs = memo(function Outputs({ outputs, revision = 0, registry, className, ...props }: OutputsProps) {
  if (outputs.length === 0) return null;
  return (
    <div
      data-slot="outputs"
      className={cn('relative flex flex-col font-mono text-[13px] leading-6', className)}
      {...props}
    >
      {revision > 0 && (
        <MotionProvider>
          <m.div
            key={revision}
            aria-hidden="true"
            initial={{ opacity: 0.14 }}
            animate={{ opacity: 0 }}
            transition={{ duration: 0.35, ease: 'easeOut' }}
            className="pointer-events-none absolute inset-0 rounded-md bg-primary"
          />
        </MotionProvider>
      )}
      {outputs.map(({ output, since }, index) =>
        output.kind === 'display' ? (
          <div key={`${index}-${since}`} className="py-2 first:pt-0 last:pb-0">
            <DisplayOutput display={output.display} registry={registry} />
          </div>
        ) : (
          <div key={index} className={outputLineVariants({ kind: output.kind })}>
            {output.text}
          </div>
        ),
      )}
    </div>
  );
});
