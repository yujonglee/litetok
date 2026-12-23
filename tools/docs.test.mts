import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { existsSync, readFileSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { test } from 'node:test'

test('relative links in Markdown and MDX point to existing files or directories', () => {
  const files = execFileSync('git', ['ls-files', '-z', '*.md', '*.mdx'], { encoding: 'utf8' })
  const missing: string[] = []
  for (const file of files.split('\0').filter(Boolean)) {
    const prose = readFileSync(file, 'utf8').replace(/^[ \t]*(`{3,}|~{3,}).*?^[ \t]*\1[ \t]*$/gms, '')
    for (const [, href] of prose.matchAll(/\[[^\]\n]*\]\(([^)\s]+)\)/g)) {
      if (!href || /^(?:[a-z][\w+.-]*:|\/|#)/i.test(href)) continue
      const path = href.replace(/[?#].*$/, '')
      if (!existsSync(resolve(dirname(file), decodeURIComponent(path)))) missing.push(`${file} → ${href}`)
    }
  }
  assert.deepEqual(missing, [])
})
