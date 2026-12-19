import { execFileSync } from 'node:child_process'
import { z } from 'zod'
import { CrateNxMetadataSchema } from './tags.mts'

export const CargoMetadataSchema = z.object({
  workspace_root: z.string(),
  target_directory: z.string(),
  packages: z.array(
    z.object({
      name: z.string(),
      version: z.string(),
      publish: z.array(z.string()).nullable(),
      manifest_path: z.string(),
      metadata: z.looseObject({ nx: CrateNxMetadataSchema.optional() }).nullish(),
      targets: z
        .array(
          z.object({
            test: z.boolean(),
            doctest: z.boolean(),
          }),
        )
        .default([]),
      dependencies: z.array(
        z.object({
          name: z.string(),
          path: z.string().nullish(),
          kind: z.string().nullish(),
          target: z.string().nullish(),
        }),
      ),
    }),
  ),
})

export type CargoMetadata = z.infer<typeof CargoMetadataSchema>
export type CargoPackage = CargoMetadata['packages'][number]

export function metadata(cwd = process.cwd()): CargoMetadata {
  return CargoMetadataSchema.parse(
    JSON.parse(
      execFileSync('cargo', ['metadata', '--no-deps', '--format-version', '1', '--locked'], { cwd, encoding: 'utf8' }),
    ),
  )
}
