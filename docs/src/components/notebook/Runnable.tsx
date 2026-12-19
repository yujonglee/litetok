import { CodeCell as NotebookCodeCell, type CodeCellProps } from '@litetok/notebook/code-cell';
import { RunnableCode as NotebookRunnableCode, type RunnableProps } from '@litetok/notebook/runnable-code';

const loadKernel = () => import('../../lib/kernel').then(module => module.kernel);

export function RunnableCode(props: Omit<RunnableProps, 'loadKernel'>) {
  return <NotebookRunnableCode {...props} loadKernel={loadKernel} />;
}

export function CodeCell(props: Omit<CodeCellProps, 'loadKernel'>) {
  return <NotebookCodeCell {...props} loadKernel={loadKernel} />;
}
