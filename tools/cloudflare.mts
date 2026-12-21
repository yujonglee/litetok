import { existsSync, readFileSync } from 'node:fs'
import { basename, dirname, join, sep } from 'node:path'
import { createNodesFromFiles, type CreateNodes, type ProjectConfiguration, type TargetConfiguration } from '@nx/devkit'
import { z } from 'zod'

export const name = 'stopdividingbyfour-cloudflare'

export interface CloudflarePluginOptions {
  typesTargetName?: string
  migrateTargetName?: string
  migrateLocalTargetName?: string
  verifyWorkerTargetName?: string
  deployTargetName?: string
}

const PackageConfigSchema = z.object({
  config: z
    .object({
      d1DatabaseId: z.string().min(1).optional(),
      sharesDatabaseId: z.string().min(1).optional(),
    })
    .optional(),
})

function toPosix(path: string): string {
  return path.split(sep).join('/')
}

function readD1DatabaseId(projectDir: string): string | undefined {
  const pkgPath = join(projectDir, 'package.json')
  if (!existsSync(pkgPath)) return undefined
  try {
    const parsed = PackageConfigSchema.safeParse(JSON.parse(readFileSync(pkgPath, 'utf8')))
    if (!parsed.success) return undefined
    return parsed.data.config?.d1DatabaseId ?? parsed.data.config?.sharesDatabaseId
  } catch {
    return undefined
  }
}

function migrationApplyCommand(projectDir: string, d1DatabaseId: string, local = false): string | undefined {
  const localFlag = local ? ' --local' : ''
  if (existsSync(join(projectDir, 'drizzle'))) {
    return `cf d1 migrations apply ${d1DatabaseId}${localFlag} --dir drizzle --pattern "drizzle/*/migration.sql"`
  }
  if (existsSync(join(projectDir, 'migrations'))) {
    return `cf d1 migrations apply ${d1DatabaseId}${localFlag}`
  }
  return undefined
}

export const createNodes: CreateNodes<CloudflarePluginOptions> = [
  '**/cloudflare.config.{ts,mts,mjs,js}',
  (configFiles, options, context) => {
    const typesTargetName = options?.typesTargetName ?? 'cf-types'
    const migrateTargetName = options?.migrateTargetName ?? 'migrate'
    const migrateLocalTargetName = options?.migrateLocalTargetName ?? 'migrate-local'
    const verifyWorkerTargetName = options?.verifyWorkerTargetName ?? 'verify-worker'
    const deployTargetName = options?.deployTargetName ?? 'deploy'

    return createNodesFromFiles(
      (configFile) => {
        const root = toPosix(dirname(configFile))
        const projectDir = join(context.workspaceRoot, root)
        const configBase = basename(configFile)
        const d1DatabaseId = readD1DatabaseId(projectDir)
        const migrateCmd = d1DatabaseId ? migrationApplyCommand(projectDir, d1DatabaseId) : undefined
        const migrateLocalCmd = d1DatabaseId ? migrationApplyCommand(projectDir, d1DatabaseId, true) : undefined

        const configInputs: NonNullable<TargetConfiguration['inputs']> = [
          `{projectRoot}/${configBase}`,
          '{projectRoot}/package.json',
          '{workspaceRoot}/tools/cloudflare.mts',
          { env: 'DOCS_WORKER_NAME' },
          'jsRuntime',
          { externalDependencies: ['cf'] },
        ]
        if (existsSync(join(projectDir, 'project.mjs'))) {
          configInputs.splice(2, 0, '{projectRoot}/project.mjs')
        }

        const deployTarget: TargetConfiguration = migrateCmd
          ? {
              executor: 'nx:run-commands',
              options: {
                cwd: '{projectRoot}',
                parallel: false,
                commands: [migrateCmd, 'cf deploy --prebuilt'],
              },
              dependsOn: ['build', verifyWorkerTargetName],
              cache: false,
              metadata: {
                technologies: ['cloudflare'],
                description: 'Verify prebuilt Worker, apply remote D1 migrations, and deploy to Cloudflare',
              },
            }
          : {
              command: 'cf deploy --prebuilt',
              options: { cwd: '{projectRoot}' },
              dependsOn: ['build', verifyWorkerTargetName],
              cache: false,
              metadata: {
                technologies: ['cloudflare'],
                description: 'Verify prebuilt Worker and deploy to Cloudflare',
              },
            }

        const targets: NonNullable<ProjectConfiguration['targets']> = {
          [typesTargetName]: {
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
          [verifyWorkerTargetName]: {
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
          [deployTargetName]: deployTarget,
        }

        if (migrateCmd && migrateLocalCmd) {
          targets[migrateTargetName] = {
            command: migrateCmd,
            options: { cwd: '{projectRoot}' },
            cache: false,
            metadata: {
              technologies: ['cloudflare'],
              description: 'Apply Cloudflare D1 migrations to remote database',
            },
          }
          targets[migrateLocalTargetName] = {
            command: migrateLocalCmd,
            options: { cwd: '{projectRoot}' },
            cache: false,
            metadata: {
              technologies: ['cloudflare'],
              description: 'Apply Cloudflare D1 migrations to local simulated database',
            },
          }
        }

        return {
          projects: {
            [root]: {
              targets,
            },
          },
        }
      },
      configFiles,
      options,
      context,
    )
  },
]
