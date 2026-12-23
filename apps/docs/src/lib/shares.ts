export const MAX_TEXT_BYTES = 32768;
export const TEXT_LIMIT = `${MAX_TEXT_BYTES / 1024} KiB`;
export const TEXT_TOO_LONG = `Keep shared text under ${TEXT_LIMIT}.`;

export type TextShareInput = {
  text: string;
  model: string;
  tokenizer: string;
  locale: string;
};

export type NewShare = TextShareInput & {
  /** Null when the model has no public tokenizer, or its count was unavailable. */
  exactTokens: number | null;
};

export type Share = NewShare & { id: string; createdAt: string };

export interface ShareStore {
  create(input: NewShare): Promise<Pick<Share, 'id' | 'exactTokens'>>;
  get(id: string): Promise<Share | null>;
  setExactTokens(id: string, exactTokens: number, input?: TextShareInput): Promise<void>;
}

export type BoundedJsonResult = { status: 'ok'; value: unknown } | { status: 'too_large' } | { status: 'invalid' };

export async function readBoundedJson(request: Request, maxBytes: number): Promise<BoundedJsonResult> {
  const lengthHeader = request.headers.get('Content-Length');
  if (lengthHeader !== null) {
    const declared = Number(lengthHeader);
    if (!Number.isFinite(declared) || declared < 0 || declared > maxBytes) {
      return { status: 'too_large' };
    }
  }

  if (!request.body) return { status: 'invalid' };

  const reader = request.body.getReader();
  const chunks: Uint8Array[] = [];
  let total = 0;

  try {
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      total += value.byteLength;
      if (total > maxBytes) {
        await reader.cancel();
        return { status: 'too_large' };
      }
      chunks.push(value);
    }
  } finally {
    reader.releaseLock();
  }

  const bytes = new Uint8Array(total);
  let offset = 0;
  for (const chunk of chunks) {
    bytes.set(chunk, offset);
    offset += chunk.byteLength;
  }

  try {
    return { status: 'ok', value: JSON.parse(new TextDecoder().decode(bytes)) };
  } catch {
    return { status: 'invalid' };
  }
}

export function shareInputFrom(
  input: unknown,
  tokenizerForModel: (model: string) => string | undefined,
): TextShareInput | null {
  if (!input || typeof input !== 'object' || !('text' in input)) return null;
  const record = input as Record<string, unknown>;
  const { text, model } = record;
  if (typeof text !== 'string' || text.trim().length === 0) return null;
  if (new TextEncoder().encode(text).byteLength > MAX_TEXT_BYTES) return null;

  if (typeof model !== 'string') return null;
  const tokenizer = tokenizerForModel(model);
  if (tokenizer === undefined) return null;

  const rawLocale = record.locale ?? 'en';
  if (typeof rawLocale !== 'string' || rawLocale.length > 64) return null;

  try {
    return {
      text,
      model,
      tokenizer,
      locale: new Intl.Locale(rawLocale).baseName,
    };
  } catch {
    return null;
  }
}
