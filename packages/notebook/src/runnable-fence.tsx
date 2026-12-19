import { CodeCell, type CodeCellProps } from './code-cell.tsx';
import { RunnableCode, type RunnableProps } from './runnable-code.tsx';

// Bind the loader in the consumer's client module so Astro can hydrate
// either component and still defer downloading the kernel until needed.
export function bindKernel(loadKernel: RunnableProps['loadKernel']) {
  return {
    CodeCell: (props: Omit<CodeCellProps, 'loadKernel'>) => <CodeCell {...props} loadKernel={loadKernel} />,
    RunnableCode: (props: Omit<RunnableProps, 'loadKernel'>) => <RunnableCode {...props} loadKernel={loadKernel} />,
  };
}
