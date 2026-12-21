export type Snapshot = {
  cells: Record<string, string>;
  locale: string;
};

export type Share = Snapshot & { id: string; createdAt: string };

export interface ShareStore {
  create(snapshot: Snapshot): Promise<string>;
  get(id: string): Promise<Share | null>;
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
