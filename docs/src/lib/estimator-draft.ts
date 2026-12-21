import { DEFAULT_TOKENIZER, MAX_TEXT_BYTES } from './shares.ts';

export interface EstimatorPreset {
  readonly id: string;
  readonly label: string;
  readonly text: string;
}

export const ESTIMATOR_PRESETS: readonly EstimatorPreset[] = [
  {
    id: 'code',
    label: 'Code',
    text: `function estimateBudget(prompt: string, maxTokens = 4096) {
  return prompt.length / 4 <= maxTokens; // drifts on code & non-ASCII
}`,
  },
  {
    id: 'japanese',
    label: 'Japanese',
    text: 'こんにちは世界！トークン数の見積もりは文字数を4で割るだけでは大きくずれます。',
  },
  {
    id: 'json',
    label: 'JSON',
    text: '{"tool":"count_tokens","model":"o200k_base","usage":{"prompt":128,"cached":64,"cost_usd":0.00042}}',
  },
];

export const DEFAULT_SAMPLE_TEXT = ESTIMATOR_PRESETS[0]!.text;

export interface EstimatorDraft {
  readonly text: string;
  readonly tokenizer: string;
  readonly touched: boolean;
  readonly shareDialogOpen: boolean;
}

const INITIAL_DRAFT: EstimatorDraft = {
  text: DEFAULT_SAMPLE_TEXT,
  tokenizer: DEFAULT_TOKENIZER,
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

export function setEstimatorTokenizer(tokenizer: string): void {
  if (draft.tokenizer === tokenizer) return;
  draft = { ...draft, tokenizer };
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

export async function createShareLink(worker: string, text: string, tokenizer: string): Promise<string> {
  const base = new URL(worker, window.location.href);
  const response = await fetch(new URL('api/shares', base), {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ text, tokenizer, locale: navigator.language }),
  });
  if (response.status === 413) throw new Error('Keep shared text under 32 KiB.');
  if (response.status === 429) throw new Error('Too many shares. Try again in a minute.');
  if (!response.ok) throw new Error('Could not create share link. Try again.');
  const { id } = await response.json<{ id: string }>();
  return new URL('s/' + id, base).href;
}

export async function fetchShareOgBlob(
  worker: string,
  text: string,
  tokenizer: string,
  signal?: AbortSignal,
): Promise<Blob> {
  const base = new URL(worker, window.location.href);
  const response = await fetch(new URL('api/shares/og.png', base), {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ text, tokenizer, locale: navigator.language }),
    signal,
  });
  if (!response.ok) throw new Error('Could not render preview image.');
  return response.blob();
}
