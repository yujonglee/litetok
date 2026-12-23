import { execFileSync } from 'node:child_process';

export function captureProvenance(inputs) {
  const git = (...args) =>
    execFileSync('git', args, { cwd: new URL('../../../', import.meta.url), encoding: 'utf8' }).trim();
  return {
    commit: git('rev-parse', 'HEAD'),
    dirty: Boolean(git('status', '--porcelain')),
    ...inputs,
  };
}
