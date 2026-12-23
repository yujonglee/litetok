import samples from './corpus-samples.ts?samples';
import { draftHistoryState, draftSearch, holdsDraft, readDraft, type SavedDraft } from './draft-url.ts';
import { DEFAULT_MODEL, resolveModel } from './model-catalog.ts';
import catalog from './model-catalog.ts?estimators';
import { MAX_TEXT_BYTES, TEXT_TOO_LONG } from './shares.ts';

export const DEFAULT_SAMPLE_TEXT = samples.find((sample) => sample.id === 'json')!.text;

/** Lets the share dialog send people back to the page's text editor. */
export const ESTIMATOR_TEXT_ID = 'try-estimator-text';

export function findSample(text: string) {
  return samples.find((sample) => sample.text === text);
}

export interface EstimatorDraft extends SavedDraft {
  readonly touched: boolean;
  readonly shareDialogOpen: boolean;
}

const INITIAL_DRAFT: EstimatorDraft = {
  text: DEFAULT_SAMPLE_TEXT,
  model: DEFAULT_MODEL,
  touched: false,
  shareDialogOpen: false,
};

/** The state of the estimator showing a saved draft, or the sample without one. */
export function draftFrom(saved?: SavedDraft): EstimatorDraft {
  return saved ? { ...INITIAL_DRAFT, ...saved, touched: true } : INITIAL_DRAFT;
}

function openedDraft(): EstimatorDraft {
  return draftFrom(
    readDraft(
      {
        search: window.location.search,
        shared: document.getElementById('shared-draft')?.textContent,
        historyState: window.history.state,
      },
      INITIAL_DRAFT,
      (model) => resolveModel(catalog, model) !== undefined,
    ),
  );
}

// Islands hydrate with the draft they were rendered with, then read this same client snapshot.
let draft = typeof window === 'undefined' ? INITIAL_DRAFT : openedDraft();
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
  const state = draftHistoryState(window.history.state, draft);
  try {
    window.history.replaceState(state, '', url);
  } catch (error) {
    // Browsers may rate-limit History writes during sustained typing.
    if (!(error instanceof DOMException && error.name === 'SecurityError')) throw error;
  }
  currentSearch = window.location.search;
  // A throttled write may silently leave the old draft under the same URL.
  const saved = currentSearch === search && holdsDraft(window.history.state, draft);
  if (!saved && retryDelay <= 16000) {
    pendingReplace = setTimeout(() => replaceSearch(search, retryDelay * 2), retryDelay);
  }
}

function restoreDraft() {
  if (window.location.search === currentSearch && !window.history.state?.estimatorDraft) return;
  clearTimeout(pendingReplace);
  currentSearch = window.location.search;
  draft = openedDraft();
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
    // Keep edits too large for a request URL local until Share is used.
    const { search, exceedsUrlLimit } = draftSearch(window.location.href, draft);
    draft = { ...draft, exceedsUrlLimit };
    replaceSearch(search);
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
