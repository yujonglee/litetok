import { z } from 'zod'
import { crates, names, npmRegistry } from '../../tools/lib/catalog.mts'
import { crateIndexUrl } from './crates.mts'

const npmPackage = z.object({ versions: z.record(z.string(), z.unknown()) })

export async function missingNames(urls: string[], request = fetch) {
  const missing: string[] = []
  const failed: string[] = []
  for (const url of urls) {
    const response = await request(url, { signal: AbortSignal.timeout(30000) })
    if (response.ok && url.startsWith(npmRegistry)) {
      // npm reserves a public placeholder when a new package is first staged.
      const { versions } = npmPackage.parse(await response.json())
      if (!Object.keys(versions).some((version) => version !== '0.0.0-stage')) missing.push(url)
      continue
    }
    await response.body?.cancel()
    if (response.status === 404) missing.push(url)
    else if (!response.ok) failed.push(`${url} (HTTP ${response.status})`)
  }
  if (failed.length) {
    const unavailable = [...failed, ...missing.map((url) => url + ' (needs bootstrap)')]
    throw new Error('Cannot check registry names: ' + unavailable.join(', '))
  }
  return missing
}

// Trusted publishing needs an existing package. Bootstrap and retry tools still accept new names.
export async function preflight(request = fetch) {
  const urls = [...crates.map(crateIndexUrl), ...names.map((name) => npmRegistry + name)]
  const missing = await missingNames(urls, request)
  if (missing.length) throw new Error('Bootstrap these names before tagging: ' + missing.join(', '))
}

if (import.meta.main) await preflight()
