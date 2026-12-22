import type { Output } from '@stopdividingbyfour/notebook-core';
import { MotionProvider } from '@stopdividingbyfour/ui/lib/motion';
import { cn, cva } from '@stopdividingbyfour/ui/lib/utils';
import * as m from 'motion/react-m';
import { dequal } from 'dequal/lite';
import { memo, type ComponentProps } from 'react';
import { DisplayRenderer, type AnyDisplayRegistry, type DisplayRendererProps } from './registry.tsx';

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

export type OutputsProps = Omit<ComponentProps<'div'>, 'children'> & {
  outputs: readonly Output[];
  revision?: number;
  registry?: AnyDisplayRegistry;
};

// Keep an equivalent plot mounted across runs. New data starts with fresh legend and scale state.
const DisplayOutput = memo(
  function DisplayOutput({ revision, ...props }: DisplayRendererProps & { revision: number }) {
    return <DisplayRenderer key={revision} {...props} />;
  },
  (previous, next) =>
    previous.registry === next.registry &&
    (next.display.type === 'line-chart' || next.display.type === 'bar-chart') &&
    dequal(previous.display, next.display),
);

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
      {outputs.map((output, index) =>
        output.kind === 'display' ? (
          <div key={index} className="py-2 first:pt-0 last:pb-0">
            <DisplayOutput display={output.display} registry={registry} revision={revision} />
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
