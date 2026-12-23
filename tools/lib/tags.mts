import { z } from 'zod'

export const ScopeTagSchema = z.enum([
  'scope:core',
  'scope:training',
  'scope:bench',
  'scope:server',
  'scope:registry',
  'scope:bindings',
  'scope:ui',
  'scope:notebook',
  'scope:reference',
  'scope:docs',
  'scope:workspace',
])
export type ScopeTag = z.infer<typeof ScopeTagSchema>

export const TypeTagSchema = z.enum([
  'type:data',
  'type:core',
  'type:bridge',
  'type:facade',
  'type:binding',
  'type:docgen',
  'type:ui',
  'type:app',
  'type:workspace',
])
export type TypeTag = z.infer<typeof TypeTagSchema>

export const LangTagSchema = z.enum(['lang:rust', 'lang:ts', 'lang:python'])
export type LangTag = z.infer<typeof LangTagSchema>

export const RuntimeTagSchema = z.enum([
  'runtime:nostd',
  'runtime:std',
  'runtime:isomorphic',
  'runtime:react',
  'runtime:astro',
  'runtime:node',
])
export type RuntimeTag = z.infer<typeof RuntimeTagSchema>

export const ReleaseTagSchema = z.enum(['release:crates', 'release:npm', 'release:pypi', 'release:private'])
export type ReleaseTag = z.infer<typeof ReleaseTagSchema>

export const CrateNxMetadataSchema = z.object({
  scope: ScopeTagSchema,
  type: TypeTagSchema,
  runtime: RuntimeTagSchema,
  testInputs: z.array(z.string()).optional(),
  testFeatures: z.array(z.string().regex(/^[a-zA-Z0-9_][a-zA-Z0-9_+.-]*$/)).optional(),
})
export type CrateNxMetadata = z.infer<typeof CrateNxMetadataSchema>

export const REQUIRED_TAG_PREFIXES = ['scope:', 'type:', 'lang:', 'runtime:', 'release:'] as const

export const TAG_SCHEMAS = {
  'scope:': ScopeTagSchema,
  'type:': TypeTagSchema,
  'lang:': LangTagSchema,
  'runtime:': RuntimeTagSchema,
  'release:': ReleaseTagSchema,
} as const
