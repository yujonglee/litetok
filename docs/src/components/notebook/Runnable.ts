import { bindKernel } from '@litetok/notebook/runnable-fence';

export const loadKernel = () => import('../../lib/kernel').then((module) => module.kernel);
export const { CodeCell, RunnableCode } = bindKernel(loadKernel);
