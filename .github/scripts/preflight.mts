import { crates, names, npmRegistry } from '../../tools/lib/catalog.mts'
import { crateIndexUrl } from './crates.mts'

// Trusted publishing needs an existing package. Bootstrap and retry tools still accept new names.
export async function preflight(request = fetch) {
  const urls = [...crates.map(crateIndexUrl), ...names.map((name) => npmRegistry + name)]
  const missing: string[] = []
  const failed: string[] = []
  for (const url of urls) {
    const response = await request(url, { signal: AbortSignal.timeout(30000) })
    await response.body?.cancel()
    if (response.status === 404) missing.push(url)
    else if (!response.ok) failed.push(`${url} (HTTP ${response.status})`)
  }
  const errors = []
  if (missing.length) errors.push('Bootstrap these names before tagging: ' + missing.join(', '))
  if (failed.length) errors.push('Cannot check registry names: ' + failed.join(', '))
  if (errors.length) throw new Error(errors.join('\n'))
}

if (import.meta.main) await preflight()
