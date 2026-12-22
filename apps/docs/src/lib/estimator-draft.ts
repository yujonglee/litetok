import samples from './corpus-samples.ts?samples';
import { DEFAULT_MODEL } from './model-catalog.ts';
import { MAX_TEXT_BYTES } from './shares.ts';

export const DEFAULT_SAMPLE_TEXT = samples.find((sample) => sample.id === 'json')!.text;

/** Lets the share dialog send people back to the page's text editor. */
export const ESTIMATOR_TEXT_ID = 'try-estimator-text';

export function findSample(text: string) {
  return samples.find((sample) => sample.text === text);
}

export interface EstimatorDraft {
  readonly text: string;
  readonly model: string;
  readonly touched: boolean;
  readonly shareDialogOpen: boolean;
}

const INITIAL_DRAFT: EstimatorDraft = {
  text: DEFAULT_SAMPLE_TEXT,
  model: DEFAULT_MODEL,
  touched: false,
  shareDialogOpen: false,
};

let draft: EstimatorDraft = INITIAL_DRAFT;
const listeners = new Set<() => void>();

function notify() {
  for (const listener of listeners) listener();
}

export function subscribeEstimatorDraft(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export function getEstimatorDraft(): EstimatorDraft {
  return draft;
}

export function getServerEstimatorDraft(): EstimatorDraft {
  return INITIAL_DRAFT;
}

export function setEstimatorText(text: string, markTouched = true): void {
  const nextTouched = markTouched ? true : draft.touched;
  if (draft.text === text && draft.touched === nextTouched) return;
  draft = { ...draft, text, touched: nextTouched };
  notify();
}

export function setEstimatorModel(model: string): void {
  if (draft.model === model) return;
  draft = { ...draft, model };
  notify();
}

export function setShareDialogOpen(shareDialogOpen: boolean): void {
  if (draft.shareDialogOpen === shareDialogOpen) return;
  draft = { ...draft, shareDialogOpen };
  notify();
}

export function resetEstimatorDraft(): void {
  draft = INITIAL_DRAFT;
  notify();
}

export function computeNaiveErrorPercent(tokens: number, naive: number): number {
  return tokens > 0 ? Math.round(((naive - tokens) / tokens) * 100) : 0;
}

export function formatNaiveDelta(percent: number): string {
  if (percent === 0) return 'Matches len/4';
  return percent > 0 ? `len/4 is +${percent}% over` : `len/4 is ${Math.abs(percent)}% under`;
}

export function validateShareText(text: string): string | undefined {
  if (text.trim().length === 0) return 'Enter text to share.';
  if (new TextEncoder().encode(text).byteLength > MAX_TEXT_BYTES) return 'Keep shared text under 32 KiB.';
  return undefined;
}
