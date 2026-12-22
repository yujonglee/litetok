import { bindKernel } from '@stopdividingbyfour/notebook-react/runnable-fence';
export { Outputs } from '@stopdividingbyfour/notebook-react/runnable-fence';

export const loadKernel = () => import('../../lib/kernel').then((module) => module.kernel);
export const { CodeCell, RunnableCode } = bindKernel(loadKernel);
