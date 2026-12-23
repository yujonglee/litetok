import { z } from 'zod';

/** Cloudflare rejects request URLs over 16 KiB. */
export const MAX_URL_LENGTH = 16 * 1024;

const draftInput = z.object({ text: z.string(), model: z.string() });
const sharedDraft = draftInput.extend({ exactTokens: z.int().nonnegative().nullable() });
const historyState = z.object({ estimatorDraft: draftInput });

export type DraftInput = Readonly<z.infer<typeof draftInput>>;

export interface SavedDraft extends DraftInput {
  readonly exactTokens?: number | null;
  /** The text is too long for the URL, so the draft lives in its history entry. */
  readonly exceedsUrlLimit?: boolean;
}

export interface DraftSource {
  readonly search: string;
  /** The JSON the Worker embeds for `?state=<id>`. */
  readonly shared?: string | null;
  readonly historyState?: unknown;
}

function parseJson(json: string): unknown {
  try {
    return JSON.parse(json);
  } catch {
    return undefined;
  }
}

const historyDraft = (state: unknown) => historyState.safeParse(state).data?.estimatorDraft;

/** The draft a page was opened with, or undefined when it should show the default one. */
export function readDraft(
  source: DraftSource,
  defaults: DraftInput,
  isKnownModel: (model: string) => boolean,
): SavedDraft | undefined {
  const params = new URLSearchParams(source.search);
  if (params.has('state')) return sharedDraft.safeParse(parseJson(source.shared ?? '')).data;

  const models = params.getAll('model');
  const texts = params.getAll('text');
  if (!models.length && !texts.length) {
    const local = historyDraft(source.historyState);
    return local && isKnownModel(local.model) ? { ...local, exceedsUrlLimit: true } : undefined;
  }
  const model = models[0] ?? defaults.model;
  if (models.length > 1 || texts.length > 1 || !isKnownModel(model)) return undefined;
  return { model, text: texts[0] ?? defaults.text };
}

/** The query for an edited draft. It replaces a share ID and keeps unrelated parameters. */
export function draftSearch(href: string, { text, model }: DraftInput): { search: string; exceedsUrlLimit: boolean } {
  const url = new URL(href);
  url.hash = '';
  url.searchParams.delete('state');
  url.searchParams.set('model', model);
  url.searchParams.set('text', text);
  const exceedsUrlLimit = url.href.length > MAX_URL_LENGTH;
  if (exceedsUrlLimit) {
    url.searchParams.delete('model');
    url.searchParams.delete('text');
  }
  return { search: url.search, exceedsUrlLimit };
}

/** The history state for a draft. It holds only drafts the URL cannot, and keeps other state. */
export function draftHistoryState(state: unknown, { text, model, exceedsUrlLimit }: SavedDraft): unknown {
  const { estimatorDraft, ...rest } = (state ?? {}) as Record<string, unknown>;
  if (exceedsUrlLimit) return { ...rest, estimatorDraft: { text, model } };
  return estimatorDraft ? rest : state;
}

/** Whether history state is what `draftHistoryState` wrote for a draft. */
export function holdsDraft(state: unknown, { text, model, exceedsUrlLimit }: SavedDraft): boolean {
  const stored = historyDraft(state);
  return exceedsUrlLimit ? stored?.text === text && stored.model === model : !stored;
}
