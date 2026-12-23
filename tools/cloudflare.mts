import { existsSync, readFileSync } from 'node:fs'
import { basename, dirname, join, sep } from 'node:path'
import { createNodesFromFiles, type CreateNodes, type ProjectConfiguration, type TargetConfiguration } from '@nx/devkit'
import { z } from 'zod'

export const name = 'stopdividingbyfour-cloudflare'

const PackageConfigSchema = z.object({
  config: z.object({ sharesDatabaseId: z.string().min(1).optional() }).optional(),
})

function toPosix(path: string): string {
  return path.split(sep).join('/')
}

function migrationApplyCommand(databaseId: string, local = false): string {
  const localFlag = local ? ' --local' : ''
  return `cf d1 migrations apply ${databaseId}${localFlag} --dir drizzle --pattern "drizzle/*/migration.sql"`
}

export const createNodes: CreateNodes = [
  '**/cloudflare.config.{ts,mts,mjs,js}',
  (configFiles, options, context) =>
    createNodesFromFiles(
      (configFile) => {
        const root = toPosix(dirname(configFile))
        const projectDir = join(context.workspaceRoot, root)
        const configBase = basename(configFile)
        const manifest = JSON.parse(readFileSync(join(projectDir, 'package.json'), 'utf8'))
        const databaseId = PackageConfigSchema.parse(manifest).config?.sharesDatabaseId
        const migrateCmd =
          databaseId && existsSync(join(projectDir, 'drizzle')) ? migrationApplyCommand(databaseId) : undefined

        const configInputs: NonNullable<TargetConfiguration['inputs']> = [
          `{projectRoot}/${configBase}`,
          '{projectRoot}/package.json',
          '{workspaceRoot}/tools/cloudflare.mts',
          'jsRuntime',
          { externalDependencies: ['cf'] },
        ]
        if (root === 'apps/docs') {
          configInputs.push('{projectRoot}/project.mjs', { env: 'DOCS_WORKER_NAME' })
        }

        const targets: NonNullable<ProjectConfiguration['targets']> = {
          'cf-types': {
            command: 'cf workers types',
            options: { cwd: '{projectRoot}' },
            cache: true,
            inputs: configInputs,
            outputs: ['{projectRoot}/.cloudflare/types'],
            metadata: {
              technologies: ['cloudflare'],
              description: 'Generate Cloudflare Workers binding and runtime types from cloudflare.config',
            },
          },
          'verify-worker': {
            command: 'cf deploy --prebuilt --dry-run',
            options: { cwd: '{projectRoot}' },
            dependsOn: ['build'],
            cache: true,
            inputs: [...configInputs, { dependentTasksOutputFiles: '**/*' }],
            metadata: {
              technologies: ['cloudflare'],
              description: 'Validate prebuilt Cloudflare Worker bundle with cf deploy --prebuilt --dry-run',
            },
          },
          deploy: {
            executor: 'nx:run-commands',
            options: {
              cwd: '{projectRoot}',
              parallel: false,
              forwardAllArgs: true,
              commands: [...(migrateCmd ? [migrateCmd] : []), 'cf deploy --prebuilt'],
            },
            dependsOn: ['build', 'verify-worker'],
            cache: false,
            metadata: {
              technologies: ['cloudflare'],
              description: migrateCmd
                ? 'Verify prebuilt Worker, apply remote D1 migrations, and deploy to Cloudflare'
                : 'Verify prebuilt Worker and deploy to Cloudflare',
            },
          },
        }

        if (databaseId && migrateCmd) {
          targets.migrate = {
            command: migrateCmd,
            options: { cwd: '{projectRoot}' },
            cache: false,
            metadata: {
              technologies: ['cloudflare'],
              description: 'Apply Cloudflare D1 migrations to remote database',
            },
          }
          targets['migrate-local'] = {
            command: migrationApplyCommand(databaseId, true),
            options: { cwd: '{projectRoot}' },
            cache: false,
            metadata: {
              technologies: ['cloudflare'],
              description: 'Apply Cloudflare D1 migrations to local simulated database',
            },
          }
        }

        return { projects: { [root]: { targets } } }
      },
      configFiles,
      options,
      context,
    ),
]
