import { bindKernel } from '@litetok/notebook-react/runnable-fence';
export { Outputs } from '@litetok/notebook-react/runnable-fence';

export const loadKernel = () => import('../../lib/kernel').then((module) => module.kernel);
export const { CodeCell, RunnableCode } = bindKernel(loadKernel);
