export interface DisplayNode<TType extends string = string> {
  readonly type: TType;
}

export interface CatalogEntry<TType extends string = string, TDisplay extends DisplayNode<TType> = DisplayNode<TType>> {
  readonly description?: string;
  readonly slots?: readonly string[];
  // Phantom property used to infer the display node type without runtime overhead.
  readonly _display?: TDisplay;
}

export type CatalogSchema = Readonly<Record<string, CatalogEntry>>;

export type CatalogDisplayMap<TSchema extends CatalogSchema> = {
  readonly [K in keyof TSchema & string]: TSchema[K] extends CatalogEntry<string, infer D>
    ? D extends DisplayNode<K>
      ? D
      : DisplayNode<K>
    : DisplayNode<K>;
};

export type CatalogDisplay<TSchema extends CatalogSchema> = CatalogDisplayMap<TSchema>[keyof TSchema & string];

export interface AnyDisplayCatalog {
  readonly types: readonly string[];
  has(type: string): boolean;
  is(value: unknown): value is DisplayNode;
}

export interface DisplayCatalog<TSchema extends CatalogSchema = CatalogSchema> extends AnyDisplayCatalog {
  readonly entries: TSchema;
  readonly types: readonly (keyof TSchema & string)[];
  has(type: string): type is keyof TSchema & string;
  declare<D extends CatalogDisplay<TSchema>>(display: D): D;
  is(value: unknown): value is CatalogDisplay<TSchema>;
}

const declaredDisplays = new WeakSet<object>();

export function declareDisplay<D extends DisplayNode>(display: D): D {
  declaredDisplays.add(display);
  return display;
}

export function isDisplay(value: unknown): value is DisplayNode {
  return (
    typeof value === 'object' &&
    value !== null &&
    declaredDisplays.has(value) &&
    typeof (value as { readonly type?: unknown }).type === 'string'
  );
}

export function displayEntry<D extends DisplayNode>(meta?: {
  readonly description?: string;
  readonly slots?: readonly string[];
}): CatalogEntry<D['type'], D> {
  return {
    ...(meta?.description !== undefined ? { description: meta.description } : {}),
    ...(meta?.slots !== undefined ? { slots: meta.slots } : {}),
  };
}

// Defines a closed set of display types. Displays built via `catalog.declare` are tagged by
// reference so plain objects with a matching `type` field remain ordinary cell results.
export function defineCatalog<TSchema extends CatalogSchema>(entries: TSchema): DisplayCatalog<TSchema> {
  const types = Object.freeze(Object.keys(entries)) as readonly (keyof TSchema & string)[];
  const allowed = new Set<string>(types);

  const has = (type: string): type is keyof TSchema & string => allowed.has(type);

  const declare = <D extends CatalogDisplay<TSchema>>(display: D): D => {
    if (!has(display.type)) {
      throw new TypeError(`display type '${display.type}' is not in this catalog`);
    }
    return declareDisplay(display);
  };

  const is = (value: unknown): value is CatalogDisplay<TSchema> => isDisplay(value) && has(value.type);

  return { entries, types, has, declare, is };
}

export function extendCatalog<TBase extends CatalogSchema, TExtra extends CatalogSchema>(
  base: DisplayCatalog<TBase>,
  extra: TExtra,
): DisplayCatalog<TBase & TExtra> {
  return defineCatalog({ ...base.entries, ...extra } as TBase & TExtra);
}
