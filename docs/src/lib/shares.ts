export type Snapshot = {
  cells: Record<string, string>;
  locale: string;
};

export type Share = Snapshot & { id: string; createdAt: string };

export interface ShareStore {
  create(snapshot: Snapshot): Promise<string>;
  get(id: string): Promise<Share | null>;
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

export function snapshotFrom(input: unknown, defaults: Record<string, string>): Snapshot | null {
  if (!input || typeof input !== 'object' || !('locale' in input) || !('edits' in input)) return null;
  const { locale, edits } = input;
  if (typeof locale !== 'string' || locale.length > 64 || !edits || typeof edits !== 'object' || Array.isArray(edits))
    return null;

  const cells = { ...defaults };
  for (const [id, source] of Object.entries(edits)) {
    if (!Object.hasOwn(defaults, id) || typeof source !== 'string') return null;
    cells[id] = source;
  }

  try {
    return { cells, locale: new Intl.Locale(locale).baseName };
  } catch {
    return null;
  }
}
