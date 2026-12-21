import type { AnyDisplayRegistry } from '../components/registry.tsx';
import { CodeCell, type CodeCellProps } from './code-cell.tsx';
import { RunnableCode, type RunnableCodeProps, type RunnableProps } from './runnable-code.tsx';

export { Outputs } from '../components/outputs.tsx';

export type BindKernelOptions = {
  readonly registry?: AnyDisplayRegistry;
};

// Bind the loader in the consumer's client module so Astro can hydrate
// either component and still defer downloading the kernel until needed.
export function bindKernel(loadKernel: RunnableProps['loadKernel'], options?: BindKernelOptions) {
  return {
    CodeCell: (props: Omit<CodeCellProps, 'loadKernel'>) => (
      <CodeCell registry={options?.registry} {...props} loadKernel={loadKernel} />
    ),
    RunnableCode: (props: Omit<RunnableCodeProps, 'loadKernel'>) => (
      <RunnableCode registry={options?.registry} {...props} loadKernel={loadKernel} />
    ),
  };
}
