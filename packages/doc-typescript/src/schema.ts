import { z } from 'zod';

export const groups = ['classes', 'functions', 'types'] as const;
export const languages = ['python', 'typescript'] as const;

const doc = z.string().trim().min(1);

const memberSchema = z
  .strictObject({
    name: z.string().min(1),
    kind: z.enum(['constructor', 'static', 'property', 'method']),
    signature: z.string().min(1),
    /** Markdown. PyO3 has no docstring for a constructor, so its class describes it. */
    doc: doc.nullable(),
  })
  .refine(({ kind, doc }) => doc !== null || kind === 'constructor', 'only a constructor may have no doc');

const symbolSchema = z.strictObject({
  name: z.string().min(1),
  group: z.enum(groups),
  signature: z.string().min(1),
  doc,
  members: z.array(memberSchema),
});

/** What both generators write and the docs app reads. */
export const referenceSchema = z.strictObject({
  language: z.enum(languages),
  package: z.string().min(1),
  symbols: z.array(symbolSchema).min(1),
});

export type Reference = z.infer<typeof referenceSchema>;
export type ReferenceSymbol = Reference['symbols'][number];
export type ReferenceMember = ReferenceSymbol['members'][number];
export type Language = Reference['language'];
