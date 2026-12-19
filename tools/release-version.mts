import assert from 'node:assert/strict'
import semver from 'semver'
import { Version } from '../.github/scripts/catalog.mts'

export function parseNextVersion(specifier: string, current: Version): Version {
  const parsed = Version.safeParse(specifier)
  assert(parsed.success && semver.gt(parsed.data, current), 'Expected a stable version greater than ' + current)
  return parsed.data
}
