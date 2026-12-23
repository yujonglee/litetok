import { z } from 'zod';
import samples from './corpus-samples.ts?samples';
import { DEFAULT_MODEL, resolveModel } from './model-catalog.ts';
import catalog from './model-catalog.ts?estimators';
import { MAX_TEXT_BYTES, TEXT_TOO_LONG } from './shares.ts';

export const DEFAULT_SAMPLE_TEXT = samples.find((sample) => sample.id === 'json')!.text;

/** Lets the share dialog send people back to the page's text editor. */
export const ESTIMATOR_TEXT_ID = 'try-estimator-text';

export function findSample(text: string) {
  return samples.find((sample) => sample.text === text);
}

export interface EstimatorDraft {
  readonly text: string;
  readonly model: string;
  readonly exactTokens?: number | null;
  readonly exceedsUrlLimit?: boolean;
  readonly touched: boolean;
  readonly shareDialogOpen: boolean;
}

const INITIAL_DRAFT: EstimatorDraft = {
  text: DEFAULT_SAMPLE_TEXT,
  model: DEFAULT_MODEL,
  touched: false,
  shareDialogOpen: false,
};

const draftInput = z.object({
  text: z.string(),
  model: z.string(),
});
const sharedDraft = draftInput.extend({ exactTokens: z.int().nonnegative().nullable() });

function readDraft(): EstimatorDraft {
  const params = new URLSearchParams(window.location.search);
  if (params.has('state')) {
    const json = document.getElementById('shared-draft')?.textContent;
    if (!json) return INITIAL_DRAFT;
    try {
      return { ...INITIAL_DRAFT, ...sharedDraft.parse(JSON.parse(json)), touched: true };
    } catch {
      return INITIAL_DRAFT;
    }
  }

  const models = params.getAll('model');
  const texts = params.getAll('text');
  if (!models.length && !texts.length) {
    const local = draftInput.safeParse(window.history.state?.estimatorDraft);
    if (!local.success || !resolveModel(catalog, local.data.model)) return INITIAL_DRAFT;
    return { ...INITIAL_DRAFT, ...local.data, touched: true, exceedsUrlLimit: true };
  }
  const model = models[0] ?? DEFAULT_MODEL;
  if (models.length > 1 || texts.length > 1 || !resolveModel(catalog, model)) return INITIAL_DRAFT;
  return { ...INITIAL_DRAFT, model, text: texts[0] ?? DEFAULT_SAMPLE_TEXT, touched: true };
}

// Both prerendered islands hydrate with INITIAL_DRAFT, then read this same client snapshot.
let draft = typeof window === 'undefined' ? INITIAL_DRAFT : readDraft();
const listeners = new Set<() => void>();

function notify() {
  for (const listener of listeners) listener();
}

// Section links can leave earlier versions of the query in the Back/Forward history.
let currentSearch = typeof window === 'undefined' ? '' : window.location.search;
let pendingReplace: ReturnType<typeof setTimeout> | undefined;

function replaceSearch(search: string, retryDelay = 1000) {
  clearTimeout(pendingReplace);
  const url = new URL(window.location.href);
  url.search = search;
  // Keep oversized drafts on the same history entry as their section, outside the request URL.
  let state = window.history.state;
  if (draft.exceedsUrlLimit) {
    state = { ...state, estimatorDraft: { text: draft.text, model: draft.model } };
  } else if (state?.estimatorDraft) {
    state = { ...state };
    delete state.estimatorDraft;
  }
  try {
    window.history.replaceState(state, '', url);
  } catch (error) {
    // Browsers may rate-limit History writes during sustained typing.
    if (!(error instanceof DOMException && error.name === 'SecurityError')) throw error;
  }
  currentSearch = window.location.search;
  // A throttled write may silently leave the old draft under the same URL.
  const stored = window.history.state?.estimatorDraft;
  const expected = state?.estimatorDraft;
  const saved = currentSearch === search && stored?.text === expected?.text && stored?.model === expected?.model;
  if (!saved && retryDelay <= 16000) {
    pendingReplace = setTimeout(() => replaceSearch(search, retryDelay * 2), retryDelay);
  }
}

function restoreDraft() {
  if (window.location.search === currentSearch && !window.history.state?.estimatorDraft) return;
  clearTimeout(pendingReplace);
  currentSearch = window.location.search;
  draft = readDraft();
  notify();
}

export function subscribeEstimatorDraft(listener: () => void): () => void {
  listeners.add(listener);
  if (typeof window !== 'undefined') window.addEventListener('popstate', restoreDraft);
  return () => {
    listeners.delete(listener);
    if (!listeners.size && typeof window !== 'undefined') window.removeEventListener('popstate', restoreDraft);
  };
}

export function getEstimatorDraft(): EstimatorDraft {
  return draft;
}

export function getServerEstimatorDraft(): EstimatorDraft {
  return INITIAL_DRAFT;
}

function editDraft(text: string, model: string) {
  draft = { ...draft, text, model, touched: true, exactTokens: undefined };
  if (typeof window !== 'undefined') {
    const url = new URL(window.location.href);
    url.searchParams.delete('state');
    url.searchParams.set('model', model);
    url.searchParams.set('text', text);
    // Cloudflare rejects request URLs over 16 KiB. Keep large edits local until Share is used.
    const exceedsUrlLimit = url.href.length - url.hash.length > 16 * 1024;
    if (exceedsUrlLimit) {
      url.searchParams.delete('model');
      url.searchParams.delete('text');
    }
    draft = { ...draft, exceedsUrlLimit };
    replaceSearch(url.search);
  }
  notify();
}

export function setEstimatorText(text: string): void {
  if (draft.text === text && draft.touched) return;
  editDraft(text, draft.model);
}

export function setEstimatorModel(model: string): void {
  if (draft.model === model) return;
  editDraft(draft.text, model);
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

export function validateShareText(text: string): string | undefined {
  if (text.trim().length === 0) return 'Enter text to share.';
  if (new TextEncoder().encode(text).byteLength > MAX_TEXT_BYTES) return TEXT_TOO_LONG;
  return undefined;
}
