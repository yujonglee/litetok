import { ScratchpadCells } from '@litetok/notebook-react/scratchpad';
import { loadKernel } from './Runnable';

export function Scratchpad() {
  return <ScratchpadCells loadKernel={loadKernel} />;
}
